use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
pub struct MkvTrackProperties {
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub language_ietf: String,
    #[serde(default)]
    pub track_name: String,
    #[serde(default)]
    pub forced_track: bool,
    #[serde(default)]
    pub codec_id: String,
    #[serde(default)]
    pub default_track: bool,
    #[serde(default)]
    pub enabled_track: bool,
    #[serde(default)]
    pub flag_hearing_impaired: bool,
    #[serde(default)]
    pub tag_number_of_frames: String,
    #[serde(default)]
    pub tag_number_of_bytes: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MkvTrack {
    pub id: u64,
    #[serde(rename = "type")]
    pub track_type: String,
    pub codec: String,
    #[serde(default)]
    pub properties: MkvTrackProperties,
}

#[derive(Debug, Deserialize)]
pub struct MkvIdentifyOutput {
    pub tracks: Vec<MkvTrack>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubtitleFormat {
    Ass,
    Srt,
}

#[derive(Debug, Clone)]
pub struct AssDialogue {
    pub layer: u32,
    pub start: String,
    pub end: String,
    pub style: String,
    pub name: String,
    pub margin_l: String,
    pub margin_r: String,
    pub margin_v: String,
    pub effect: String,
    pub raw_text: String,
    pub tag_prefix: String,
    pub clean_text: String,
}

#[derive(Debug, Clone, Default)]
pub struct AssFile {
    pub script_info: Vec<String>,
    pub aegisub_garbage: Vec<String>,
    pub v4_styles: Vec<String>,
    pub events_header: Vec<String>,
    pub dialogues: Vec<AssDialogue>,
    pub extra_sections: Vec<(String, Vec<String>)>,
}

#[derive(Debug, Clone)]
pub struct SrtEntry {
    pub index: usize,
    pub start: String,
    pub end: String,
    pub text: String,
}
