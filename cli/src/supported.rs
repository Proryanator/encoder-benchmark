const SUPPORTED_ENCODERS: [&'static str; 13] = [
    "h264_nvenc",
    "hevc_nvenc",
    "h264_amf",
    "hevc_amf",
    "h264_qsv",
    "hevc_qsv",
    "av1_qsv",
    "h264_videotoolbox",
    "hevc_videotoolbox",
    "prores_videotoolbox",
    "h264_vaapi",
    "hevc_vaapi",
    "av1_vaapi",
];

const ENCODE_FILES: [&'static str; 8] = [
    "720-60.y4m",
    "720-120.y4m",
    "1080-60.y4m",
    "1080-120.y4m",
    "2k-60.y4m",
    "2k-120.y4m",
    "4k-60.y4m",
    "4k-120.y4m",
];

pub fn is_encoder_supported(potential_encoder: &String) -> bool {
    return SUPPORTED_ENCODERS.contains(&potential_encoder.as_str());
}

pub fn get_supported_encoders() -> [&'static str; 13] {
    return SUPPORTED_ENCODERS;
}

pub fn get_supported_inputs() -> [&'static str; 8] {
    return ENCODE_FILES;
}

#[cfg(test)]
mod tests {
    use super::{get_supported_encoders, is_encoder_supported};

    #[test]
    fn av1_vaapi_is_supported() {
        assert!(is_encoder_supported(&"av1_vaapi".to_string()));
    }

    #[test]
    fn vaapi_encoders_are_listed_last() {
        assert_eq!(
            &get_supported_encoders()[10..],
            &["h264_vaapi", "hevc_vaapi", "av1_vaapi"]
        );
    }
}
