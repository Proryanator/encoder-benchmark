use std::collections::HashMap;

use crate::permute::Permute;
use crate::resolutions::map_res_to_bitrate;

pub struct Vaapi {
    profile: &'static str,
    permutations: Vec<String>,
    index: i32,
}

impl Vaapi {
    pub fn new(encoder: &str, ten_bit: bool) -> Self {
        Self {
            profile: if encoder == "hevc_vaapi" && ten_bit {
                "main10"
            } else if encoder == "hevc_vaapi" || encoder == "av1_vaapi" {
                "main"
            } else {
                "high"
            },
            permutations: Vec::new(),
            index: -1,
        }
    }

    pub fn get_benchmark_settings(&self) -> String {
        format!("-rc_mode CBR -profile:v {}", self.profile)
    }

    fn has_next(&self) -> bool {
        self.index + 1 < self.permutations.len() as i32
    }
}

impl Iterator for Vaapi {
    type Item = (usize, String);

    fn next(&mut self) -> Option<Self::Item> {
        if !self.has_next() {
            return None;
        }

        self.index += 1;
        let index = self.index as usize;
        Some((index, self.permutations.get(index).unwrap().to_string()))
    }
}

impl Permute for Vaapi {
    fn init(&mut self) -> &Vec<String> {
        self.run_standard_only()
    }

    fn run_standard_only(&mut self) -> &Vec<String> {
        self.index = -1;
        self.permutations.clear();
        self.permutations.push(self.get_benchmark_settings());
        &self.permutations
    }

    fn get_resolution_to_bitrate_map(fps: u32) -> HashMap<String, u32> {
        let mut map = HashMap::new();
        let mut bitrates: [u32; 4] = [20, 35, 50, 85];

        if fps == 120 {
            bitrates.iter_mut().for_each(|bitrate| *bitrate *= 2);
        }

        map_res_to_bitrate(&mut map, bitrates);
        map
    }
}

#[cfg(test)]
mod tests {
    use super::Vaapi;
    use crate::permute::Permute;

    #[test]
    fn h264_uses_high_profile() {
        assert_eq!(
            Vaapi::new("h264_vaapi", false).get_benchmark_settings(),
            "-rc_mode CBR -profile:v high"
        );
    }

    #[test]
    fn hevc_uses_main_profile() {
        assert_eq!(
            Vaapi::new("hevc_vaapi", false).get_benchmark_settings(),
            "-rc_mode CBR -profile:v main"
        );
    }

    #[test]
    fn ten_bit_hevc_uses_main10_profile() {
        assert_eq!(
            Vaapi::new("hevc_vaapi", true).get_benchmark_settings(),
            "-rc_mode CBR -profile:v main10"
        );
    }

    #[test]
    fn av1_uses_main_profile_for_eight_and_ten_bit() {
        for ten_bit in [false, true] {
            assert_eq!(
                Vaapi::new("av1_vaapi", ten_bit).get_benchmark_settings(),
                "-rc_mode CBR -profile:v main"
            );
        }
    }

    #[test]
    fn standard_permutation_can_be_iterated() {
        let mut vaapi = Vaapi::new("h264_vaapi", false);
        vaapi.init();
        assert_eq!(vaapi.next().unwrap().1, vaapi.get_benchmark_settings());
        assert!(vaapi.next().is_none());
    }
}
