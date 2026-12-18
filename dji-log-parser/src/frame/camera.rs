use serde::Serialize;
#[cfg(target_arch = "wasm32")]
use tsify_next::Tsify;

use super::photos::Photo;
use crate::record::camera::SDCardState;

#[derive(Serialize, Debug, Default, Clone)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(target_arch = "wasm32", derive(Tsify))]
pub struct FrameCamera {
    /// Indicates if a photo is taken, in the frame of the photo only. Each photo of a burst or
    /// of an exposure bracket has its own frame, the next ones following the first one by up to
    /// a few seconds: when the camera records show them. A panorama is a single photo.
    pub is_photo: bool,
    /// Indicates if the photo of this frame belongs to the same series, a burst or an exposure
    /// bracket, as the photo before it: false for the first photo of a series and for the others
    pub continues_series: bool,
    /// Indicates if the camera is recording a video
    pub is_video: bool,
    /// Indicates if an SD card is inserted
    pub sd_card_is_inserted: bool,
    /// Current state of the SD card
    #[cfg_attr(target_arch = "wasm32", tsify(optional))]
    pub sd_card_state: Option<SDCardState>,
}

impl FrameCamera {
    pub(super) fn set_photo(&mut self, photo: Photo) {
        self.is_photo = true;
        self.continues_series = photo == Photo::Next;
    }
}
