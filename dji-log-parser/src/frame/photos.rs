use std::collections::VecDeque;

use crate::record::camera::{Camera, CameraPhotoState, CameraWorkMode};

/// The numbers of photos the cameras offer for a series: bursts and exposure brackets. Series of
/// 3 and 5 were seen in logs.
const SERIES: [u32; 5] = [3, 5, 7, 10, 14];
/// Camera records, about one per second, without a photo written that end a panorama outside of the
/// Pano flight mode: just after it, or on an aircraft that doesn't write it. The shots of a
/// panorama are written every one or two records.
const PANORAMA_END: u32 = 10;
/// Camera records after a photo in which another one can be found from the free space only: the
/// photos of an interval follow each other, and some cameras take several seconds to write them.
/// From 15, the picture put together after a panorama is taken as another photo.
const INTERVAL_END: u32 = 8;

/// A photo found
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Photo {
    /// A photo of its own, or the first one of a series
    New,
    /// Another photo of the same series as the one before
    Next,
}

/// Finds the photos in the camera and Custom records.
///
/// The Custom records mark each press of the shutter, but the recent aircraft don't write them.
/// The camera records show what the camera is shooting, about once per second: several photos can
/// be taken in between. The photos left and the free space of the SD card tell them. The shutter
/// button of the remote controller confirms them, but isn't enough: a photo can be taken from the
/// screen or by a mission, and the camera ignores a press while it is busy.
#[derive(Default)]
pub(super) struct PhotoCounter {
    /// Whether a Custom record marked a photo: the presses of the shutter come from the Custom
    /// records then, the camera records miss some of them
    has_custom: bool,
    /// Whether the camera records marked the photo they are showing
    is_marked: bool,
    previous: Option<Previous>,
    series: Option<Series>,
    /// Camera records since the last photo written by a panorama, while there is one
    panorama: Option<u32>,
    is_pano_mode: bool,
    /// Whether no shot was seen since the aircraft entered the Pano flight mode
    is_pano_start: bool,
    /// Camera records since the last photo of the camera records
    since_photo: Option<u32>,
    /// Photos taken that aren't written on the SD card yet
    unwritten: u32,
    is_shutter_down: bool,
    /// Whether the shutter button was pressed since the last photo
    is_pressed: bool,
    /// Photos found that no frame has yet: each has its own frame
    pending: VecDeque<Photo>,
    /// How much the photos left dropped since the last single photo, on the cameras that take a
    /// photo off them as it is shot. The others do once it is written, maybe in two times.
    taken_ahead: Option<u32>,
}

/// What the previous camera record showed
struct Previous {
    state: CameraPhotoState,
    is_storing: bool,
    /// In photo mode, without a video being recorded
    is_photo_mode: bool,
    free: u32,
    left: u32,
}

/// A series of photos being taken
struct Series {
    /// Photos already given, the press of the shutter included
    given: u32,
    /// Photos the camera took off the photos left before writing any of them
    reserved: Option<u32>,
    /// How much the photos left dropped since the series started
    taken: u32,
}

impl Series {
    /// The number of photos known so far. The photos left are an estimate of the camera, from
    /// the free space: they can drop by one less than the photos of the series.
    fn count(&self, is_over: bool) -> u32 {
        let size = |photos: u32| SERIES.into_iter().find(|&size| size >= photos);
        match self.reserved {
            Some(reserved) => size(reserved).unwrap_or(1),
            None if self.taken == 0 => 1,
            None => match size(self.taken) {
                Some(size) if is_over => size,
                Some(_) => self.taken,
                None => 1,
            },
        }
    }
}

impl PhotoCounter {
    /// The next photo to give to a frame
    pub(super) fn take(&mut self) -> Option<Photo> {
        self.pending.pop_front()
    }

    /// Adds a photo, for a next frame
    pub(super) fn put_off(&mut self, photo: Photo) {
        self.pending.push_back(photo);
    }

    /// Takes a Custom record that marks a photo. Returns whether the photo is a new one.
    pub(super) fn push_custom(&mut self) -> bool {
        // The first photo of the log may have been shown by a camera record just before
        let is_known = !self.has_custom && self.is_marked;
        self.has_custom = true;
        !is_known
    }

    /// Takes the state of the shutter button of the remote controller
    pub(super) fn push_shutter(&mut self, is_down: bool) {
        self.is_pressed |= is_down && !self.is_shutter_down;
        self.is_shutter_down = is_down;
    }

    /// Takes whether the aircraft is in the Pano flight mode: it enters it once per panorama
    pub(super) fn push_pano_mode(&mut self, is_pano_mode: bool) {
        self.is_pano_start = is_pano_mode && (self.is_pano_start || !self.is_pano_mode);
        self.is_pano_mode = is_pano_mode;
    }

    /// Takes a camera record: the photos it tells are then given by [`Self::take`]
    pub(super) fn push_camera(&mut self, camera: &Camera) {
        let state = camera.photo_state;
        let free = camera.sd_card_remain_capacity;
        let left = camera.remain_photo_num;
        let is_photo_mode =
            !camera.is_recording && matches!(camera.work_mode, CameraWorkMode::Capture);
        let previous = self.previous.replace(Previous {
            state,
            is_storing: camera.is_ddr_storing,
            is_photo_mode,
            free,
            left,
        });
        let was = previous.as_ref().map(|previous| previous.state);
        let is_new = state != CameraPhotoState::None && was != Some(state);
        let in_photo_mode = is_photo_mode
            && previous
                .as_ref()
                .is_some_and(|previous| previous.is_photo_mode);
        let is_written = in_photo_mode
            && previous
                .as_ref()
                .is_some_and(|previous| free < previous.free);
        let taken = match &previous {
            Some(previous) if in_photo_mode => previous.left.saturating_sub(left),
            _ => 0,
        };

        // A panorama is one photo, whatever the number of shots it is made of: the camera shows
        // some of them only, maybe none
        let is_hidden_shot = self.is_pano_start && is_written && self.unwritten == 0;
        if state == CameraPhotoState::Panorama || is_hidden_shot {
            if self.panorama.is_none() || self.is_pano_start {
                self.shoot();
            }
            self.is_pano_start = false;
            self.panorama = Some(0);
        } else if let Some(records) = &mut self.panorama {
            let is_going_on = is_written || self.is_pano_mode;
            *records = if is_going_on { 0 } else { *records + 1 };
            if *records > PANORAMA_END || !is_photo_mode && !self.is_pano_mode {
                self.panorama = None;
            }
        }

        if is_new && state == CameraPhotoState::Series {
            self.shoot();
            self.series = Some(Series {
                given: 1,
                reserved: None,
                taken: 0,
            });
        }
        if let Some(series) = &mut self.series {
            if taken >= SERIES[0] && !is_written && series.reserved.is_none() {
                series.reserved = Some(taken);
            }
            series.taken += taken;
            let is_over = state != CameraPhotoState::Series;
            let count = series.count(is_over).max(series.given);
            for _ in series.given..count {
                self.pending.push_back(Photo::Next);
            }
            series.given = count;
            if is_over {
                self.series = None;
            }
        }

        // The photos of an interval, or taken one after the other
        self.since_photo = self.since_photo.map(|records| records + 1);
        if state == CameraPhotoState::Single {
            // Still shooting once the previous photo is stored: another one
            let is_next = previous
                .as_ref()
                .is_some_and(|previous| previous.is_storing && !camera.is_ddr_storing);
            if is_new {
                self.taken_ahead = (taken > 0).then_some(0);
            } else if let Some(ahead) = &mut self.taken_ahead {
                *ahead = (*ahead + taken).saturating_sub(u32::from(is_next));
            }
            if is_new || is_next {
                self.shoot();
                self.is_pressed = false;
                self.unwritten += 1;
                self.since_photo = Some(0);
            }
        }
        if is_written {
            // Written without having been shown: while the camera was still shooting, if it took
            // another photo off the photos left or if the shutter was pressed again, or between
            // two records
            let was_single = was == Some(CameraPhotoState::Single);
            let was_idle = state == CameraPhotoState::None
                && was == Some(CameraPhotoState::None)
                && previous
                    .as_ref()
                    .is_some_and(|previous| !previous.is_storing)
                && self
                    .since_photo
                    .is_some_and(|records| records <= INTERVAL_END);
            let is_ahead = was_single && self.taken_ahead.is_some_and(|ahead| ahead > 0);
            if self.unwritten == 0
                && !self.has_custom
                && self.panorama.is_none()
                && (was_idle || is_ahead || was_single && self.is_pressed)
            {
                self.pending.push_back(Photo::New);
                self.is_pressed = false;
                self.since_photo = Some(0);
                if is_ahead {
                    self.taken_ahead = self.taken_ahead.map(|ahead| ahead - 1);
                }
            }
            self.unwritten = self.unwritten.saturating_sub(1);
        }

        if state == CameraPhotoState::None {
            self.is_marked = false;
        }
    }

    /// A photo shown by the camera records: already known when the Custom records mark them
    fn shoot(&mut self) {
        if !self.has_custom {
            self.is_marked = true;
            self.pending.push_back(Photo::New);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use binrw::BinRead;
    use std::io::Cursor;

    const NONE: u8 = 0;
    const SINGLE: u8 = 1;
    const SERIES: u8 = 2;
    const PANORAMA: u8 = 4;

    /// A camera record in photo mode
    fn camera(state: u8, is_storing: bool, free: u32, left: u32) -> Camera {
        let mut bytes = vec![state << 3, 0, u8::from(is_storing) << 3, 0, 0];
        for value in [64_000, free, left, 0] {
            bytes.extend(u32::to_le_bytes(value));
        }
        bytes.extend([0; 3]);
        Camera::read(&mut Cursor::new(bytes)).unwrap()
    }

    /// The photos found in each of the records: state, storing, free space, photos left
    fn count(counter: &mut PhotoCounter, records: &[(u8, bool, u32, u32)]) -> Vec<u32> {
        records
            .iter()
            .map(|&(state, is_storing, free, left)| {
                let before = counter.pending.len();
                counter.push_camera(&camera(state, is_storing, free, left));
                (counter.pending.len() - before) as u32
            })
            .collect()
    }

    #[test]
    fn a_photo_shown_by_several_records_is_one_photo() {
        let photos = count(
            &mut PhotoCounter::default(),
            &[
                (NONE, false, 1000, 100),
                (SINGLE, false, 1000, 99),
                (SINGLE, true, 1000, 99),
                (NONE, false, 990, 99),
                (NONE, false, 990, 99),
            ],
        );
        assert_eq!(photos, [0, 1, 0, 0, 0]);
    }

    #[test]
    fn the_photo_shown_before_its_custom_record_is_counted_once() {
        let mut counter = PhotoCounter::default();
        assert_eq!(
            count(
                &mut counter,
                &[(NONE, false, 1000, 100), (SINGLE, false, 1000, 100)]
            ),
            [0, 1]
        );
        assert!(!counter.push_custom());
        assert_eq!(count(&mut counter, &[(NONE, false, 990, 99)]), [0]);

        // The next ones come from the Custom records
        assert!(counter.push_custom());
        assert_eq!(count(&mut counter, &[(SINGLE, false, 990, 99)]), [0]);
    }

    #[test]
    fn a_series_started_by_a_custom_record_has_its_three_photos() {
        let mut counter = PhotoCounter::default();
        assert_eq!(
            count(&mut counter, &[(NONE, false, 15_021, 519)]),
            [0],
            "before the series"
        );
        assert!(counter.push_custom());
        let photos = count(
            &mut counter,
            &[
                (SERIES, true, 15_000, 519),
                (SERIES, true, 14_966, 518),
                (NONE, false, 14_935, 517),
            ],
        );
        // The photos left dropped by two only: the camera takes three photos at least
        assert_eq!(photos.iter().sum::<u32>(), 2);
        assert_eq!(counter.pending, [Photo::Next; 2]);
    }

    #[test]
    fn a_series_taken_off_the_photos_left_at_once_has_its_five_photos() {
        let mut counter = PhotoCounter::default();
        let photos = count(
            &mut counter,
            &[
                (NONE, false, 39_046, 411),
                (SERIES, false, 39_046, 411),
                (SERIES, false, 39_046, 407),
                (SERIES, true, 39_046, 407),
                (SERIES, false, 38_970, 407),
                (NONE, false, 38_670, 407),
            ],
        );
        assert_eq!(photos, [0, 1, 4, 0, 0, 0]);
        let photos: Vec<Photo> = std::iter::from_fn(|| counter.take()).collect();
        assert_eq!(photos[0], Photo::New);
        assert_eq!(photos[1..], [Photo::Next; 4]);
    }

    #[test]
    fn a_panorama_is_one_photo() {
        let mut counter = PhotoCounter::default();
        let photos = count(
            &mut counter,
            &[
                (NONE, false, 1000, 100),
                (PANORAMA, false, 1000, 99),
                (NONE, true, 1000, 99),
                (NONE, false, 990, 98),
                (PANORAMA, false, 980, 97),
                (NONE, false, 970, 97),
            ],
        );
        assert_eq!(photos, [0, 1, 0, 0, 0, 0]);

        // Another one, long after
        let idle = [(NONE, false, 970, 97); PANORAMA_END as usize + 1];
        assert_eq!(count(&mut counter, &idle).iter().sum::<u32>(), 0);
        assert_eq!(count(&mut counter, &[(PANORAMA, false, 970, 96)]), [1]);
    }

    #[test]
    fn the_pano_flight_mode_delimits_the_panoramas() {
        let mut counter = PhotoCounter::default();
        let shot = [(PANORAMA, false, 1000, 100), (NONE, false, 1000, 100)];
        let idle = [(NONE, false, 1000, 100); PANORAMA_END as usize + 1];

        // A single one, even when nothing is written for long
        counter.push_pano_mode(true);
        assert_eq!(count(&mut counter, &shot), [1, 0]);
        counter.push_pano_mode(true);
        assert_eq!(count(&mut counter, &idle).iter().sum::<u32>(), 0);
        assert_eq!(count(&mut counter, &shot), [0, 0]);

        // Another one right after
        counter.push_pano_mode(false);
        counter.push_pano_mode(true);
        assert_eq!(count(&mut counter, &shot), [1, 0]);

        // And one whose shots are only seen once written
        counter.push_pano_mode(false);
        counter.push_pano_mode(true);
        let written = [(NONE, false, 990, 99), (NONE, false, 980, 98)];
        assert_eq!(count(&mut counter, &written), [1, 0]);
    }

    #[test]
    fn a_photo_of_an_interval_missed_by_the_records_is_found_once_written() {
        let photos = count(
            &mut PhotoCounter::default(),
            &[
                (NONE, false, 1000, 100),
                (SINGLE, false, 1000, 99),
                (NONE, false, 990, 99),
                (NONE, false, 990, 99),
                (NONE, false, 980, 98),
                (SINGLE, true, 980, 97),
                (NONE, false, 970, 97),
            ],
        );
        assert_eq!(photos, [0, 1, 0, 0, 1, 1, 0]);
    }

    #[test]
    fn a_photo_of_an_interval_written_seconds_later_is_found() {
        // As a Mini 5 Pro logs three photos 4 s apart, the third one never shown
        let mut records = vec![
            (NONE, false, 225_951, 25_062),
            (SINGLE, false, 225_951, 25_062),
        ];
        records.extend([(NONE, false, 225_951, 25_061); 3]);
        records.push((SINGLE, false, 225_939, 25_059));
        records.extend([(NONE, false, 225_939, 25_058); 3]);
        records.extend([(NONE, false, 225_926, 25_058); 2]);
        records.push((NONE, false, 225_914, 25_058));
        let photos = count(&mut PhotoCounter::default(), &records);
        assert_eq!(photos.iter().sum::<u32>(), 3);
        assert_eq!(photos.last(), Some(&1));
    }

    #[test]
    fn a_press_of_the_shutter_confirms_a_photo_written_while_shooting() {
        let written = |is_pressed: bool| {
            let mut counter = PhotoCounter::default();
            let before = [(NONE, false, 400, 50), (SINGLE, false, 400, 49)];
            let after = [(SINGLE, false, 350, 49), (NONE, false, 300, 49)];
            count(&mut counter, &before);
            counter.push_shutter(is_pressed);
            counter.push_shutter(false);
            count(&mut counter, &after);
            counter.pending.len()
        };
        assert_eq!(written(false), 1);
        assert_eq!(written(true), 2);
    }

    #[test]
    fn a_drop_of_the_free_space_alone_is_not_a_photo() {
        let photos = count(
            &mut PhotoCounter::default(),
            &[(NONE, false, 1000, 100), (NONE, false, 900, 90)],
        );
        assert_eq!(photos, [0, 0]);
    }
}
