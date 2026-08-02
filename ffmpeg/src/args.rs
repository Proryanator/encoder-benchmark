use std::ffi::c_float;

use codecs::get_vendor_for_codec;
use codecs::vendor::Vendor;

pub static TCP_LISTEN: &str = "tcp://localhost:2000?listen&listen_timeout=3000&timeout=1000000";
pub static NO_OUTPUT: &str = "-f null -";

#[derive(Clone)]
pub struct FfmpegArgs {
    fps_limit: u32,
    report: bool,
    send_progress: bool,
    pub first_input: String,
    second_input: String,
    pub bitrate: u32,
    pub encoder: String,
    pub encoder_args: String,
    pub output_args: String,
    pub is_vmaf: bool,
    pub stats_period: c_float,
    pub decode: bool,
    pub ten_bit: bool,
    pub vaapi_device: String,
}

impl Default for FfmpegArgs {
    fn default() -> Self {
        FfmpegArgs {
            fps_limit: 0,
            report: false,
            send_progress: true,
            first_input: String::new(),
            second_input: String::new(),
            bitrate: u32::default(),
            encoder: String::new(),
            encoder_args: String::new(),
            output_args: NO_OUTPUT.to_string(),
            is_vmaf: false,
            // the lower the value, the more often the progress bar will update
            // but your fps calculations might be a little over-inflated
            stats_period: 0.5,
            decode: false,
            ten_bit: false,
            vaapi_device: String::from("/dev/dri/renderD128"),
        }
    }
}

impl FfmpegArgs {
    pub fn build_ffmpeg_args(
        first_input: String,
        encoder: String,
        encoder_args: &String,
        current_bitrate: u32,
        decode: bool,
        ten_bit: bool,
        vaapi_device: String,
    ) -> FfmpegArgs {
        let ffmpeg_args = FfmpegArgs {
            first_input,
            bitrate: current_bitrate,
            encoder,
            encoder_args: encoder_args.to_string(),
            decode,
            ten_bit,
            vaapi_device,
            ..Default::default()
        };

        return ffmpeg_args;
    }

    pub fn map_to_vmaf(&self, fps: u32) -> FfmpegArgs {
        let mut vmaf_args = self.clone();

        // required for having high fps inputs score correctly
        vmaf_args.fps_limit = fps;
        vmaf_args.second_input = self.first_input.clone();
        vmaf_args.first_input = String::from(TCP_LISTEN);
        vmaf_args.output_args = String::from(NO_OUTPUT);
        vmaf_args.is_vmaf = true;
        vmaf_args.send_progress = false;
        // vmaf needs to report so we can get the vmaf score
        vmaf_args.report = true;

        return vmaf_args;
    }

    pub fn to_string(&self) -> String {
        let mut output = String::new();

        // not all will want to send progress
        if self.send_progress {
            output.push_str(
                format!(
                    "-progress tcp://localhost:1234 -stats_period {} ",
                    self.stats_period
                )
                .as_str(),
            );
        }

        // always pass the '-y' flag, for output to be overwritten
        output.push_str("-y ");

        let is_vaapi = self.encoder.contains("vaapi");
        if is_vaapi && !self.decode && !self.is_vmaf {
            output.push_str(
                format!(
                    "-init_hw_device vaapi=va:{} -filter_hw_device va ",
                    self.vaapi_device
                )
                .as_str(),
            );
        }

        if self.decode {
            let vendor = get_vendor_for_codec(&self.encoder);
            let hwaccel = match vendor {
                Vendor::Nvidia => "cuda",
                Vendor::AMD => "d3d11va",
                Vendor::IntelQSV => "qsv",
                // TODO: implement this
                Vendor::Apple => "apple",
                Vendor::Vaapi => "vaapi",
                Vendor::Unknown => "error",
            };

            output.push_str("-hwaccel ");
            output.push_str(hwaccel);
            output.push(' ');

            if is_vaapi {
                output.push_str("-hwaccel_device ");
                output.push_str(&self.vaapi_device);
                output.push(' ');
            }
        }

        if self.report {
            output.push_str("-report ");
        }

        if self.fps_limit != 0 {
            output.push_str(format!("-r {} ", self.fps_limit).as_str());
        }

        output.push_str(["-i", self.first_input.as_str()].join(" ").as_str());

        if !self.second_input.is_empty() {
            if self.fps_limit != 0 {
                output.push_str(format!(" -r {}", self.fps_limit).as_str());
            }

            output.push_str([" -i", self.second_input.as_str()].join(" ").as_str());
        }

        // only apply these if we're not decoding
        if !self.decode {
            if self.is_vmaf {
                append_vmaf_only_args(&mut output);
            } else {
                if is_vaapi {
                    let upload_format = if self.ten_bit { "p010" } else { "nv12" };
                    output.push_str(format!(" -vf format={},hwupload", upload_format).as_str());
                }
                append_encode_only_args(
                    &mut output,
                    self.bitrate,
                    &self.encoder,
                    &self.encoder_args,
                );
            }
        }

        // add in pixel format of 10-bit if specified
        if self.ten_bit && !is_vaapi {
            output.push(' ');
            output.push_str("-pix_fmt yuv420p10le");
        }

        output.push(' ');
        output.push_str(self.output_args.as_str());

        return output;
    }

    pub fn setup_decode_output(&mut self) {
        let splits = self.first_input.split("y4m").collect::<Vec<&str>>();
        // we'll probably want to change the file extension at some point but, .mp4 is fine for now
        let file_prefix = splits.get(0).unwrap();
        let mut output = String::from("");
        output.push_str(file_prefix);
        output.push_str("mp4");
        self.output_args = output;
    }

    pub fn setup_decode_input(&mut self) {
        let splits = self.first_input.split("y4m").collect::<Vec<&str>>();
        // we'll probably want to change the file extension at some point but, .mp4 is fine for now
        let file_prefix = splits.get(0).unwrap();
        let mut output = String::from("");
        output.push_str(file_prefix);
        output.push_str("mp4");
        self.first_input = output;
    }

    pub fn set_no_output_for_error(&mut self) {
        self.output_args = NO_OUTPUT.to_string();
        self.send_progress = false;
    }

    pub fn to_vec(&self) -> Vec<String> {
        return self.to_string().split(" ").map(|s| s.to_string()).collect();
    }
}

fn append_encode_only_args(
    arg_str: &mut String,
    bitrate: u32,
    encoder: &String,
    encoder_args: &String,
) {
    arg_str.push_str([" -b:v", bitrate.to_string().as_str()].join(" ").as_str());
    // adding the rate amount to the end of the bitrate
    arg_str.push('M');
    arg_str.push_str([" -c:v", encoder.as_str()].join(" ").as_str());
    arg_str.push(' ');
    arg_str.push_str(encoder_args.as_str());
}

fn append_vmaf_only_args(arg_str: &mut String) {
    arg_str.push_str(
        format!(
            " -filter_complex libvmaf='n_threads={}:n_subsample=5'",
            num_cpus::get()
        )
        .as_str(),
    );
}

// TODO: get rid of this later
pub struct Cli {
    pub encoder: String,
    pub bitrate: u32,
    pub check_quality: bool,
    pub detect_overload: bool,
    pub source_file: String,
    pub test_run: bool,
    pub max_bitrate_permutation: Option<u32>,
    pub allow_duplicate_scores: bool,
    pub verbose: bool,
    pub list_supported_encoders: bool,
}

#[cfg(test)]
mod tests {
    use crate::args::{Cli, FfmpegArgs, NO_OUTPUT, TCP_LISTEN};

    static INPUT_ONE: &str = "1080-60.y4m";
    static INPUT_TWO: &str = "1080-60-2.y4m";
    static BITRATE: u32 = 6;
    static FPS_LIMIT: u32 = 60;
    static ENCODER: &str = "h264_nvenc";
    static ENCODER_ARGS: &str =
        "-preset hq -tune hq -profile:v high -rc cbr -multipass qres -rc-lookahead 8";

    #[test]
    fn default_args_test() {
        let args = FfmpegArgs::default();

        // check fields that have defaults
        assert_eq!(args.fps_limit, 0);
        assert_eq!(args.send_progress, true);
        assert_eq!(args.report, false);
        assert_eq!(args.bitrate, u32::default());
        assert_eq!(args.output_args, "-f null -");
        assert_eq!(args.is_vmaf, false);
        assert_eq!(args.stats_period, 0.5);

        // check fields that do not
        assert!(args.first_input.is_empty());
        assert!(args.second_input.is_empty());
        assert!(args.encoder.is_empty());
        assert!(args.encoder_args.is_empty());
    }

    #[test]
    fn build_all_args_test() {
        let ffmpeg_args = get_two_input_args();

        assert_eq!(ffmpeg_args.first_input, INPUT_ONE);
        assert_eq!(ffmpeg_args.second_input, INPUT_TWO);
        assert_eq!(ffmpeg_args.bitrate, BITRATE);
        assert_eq!(ffmpeg_args.encoder, ENCODER);
        assert_eq!(ffmpeg_args.encoder_args, ENCODER_ARGS);
    }

    #[test]
    fn build_only_one_input_test() {
        let ffmpeg_args = get_one_input_args();

        assert_eq!(ffmpeg_args.first_input, INPUT_ONE);
        assert_eq!(ffmpeg_args.second_input, "");
        assert_eq!(ffmpeg_args.bitrate, BITRATE);
        assert_eq!(ffmpeg_args.encoder, ENCODER);
        assert_eq!(ffmpeg_args.encoder_args, ENCODER_ARGS);
    }

    #[test]
    fn to_string_one_input_test() {
        assert_eq!(get_one_input_args().to_string(),
                   "-progress tcp://localhost:1234 -stats_period 0.5 -y -i 1080-60.y4m -b:v 6M -c:v h264_nvenc -preset hq -tune hq -profile:v high -rc cbr -multipass qres -rc-lookahead 8 -f null -"
        );
    }

    #[test]
    fn to_string_two_input_test() {
        assert_eq!(get_two_input_args().to_string(),
                   "-progress tcp://localhost:1234 -stats_period 0.5 -y -i 1080-60.y4m -i 1080-60-2.y4m -b:v 6M -c:v h264_nvenc -preset hq -tune hq -profile:v high -rc cbr -multipass qres -rc-lookahead 8 -f null -"
        );
    }

    #[test]
    fn map_to_vmaf_test() {
        let args = get_two_input_args();
        let vmaf_args = args.map_to_vmaf(FPS_LIMIT);

        assert_eq!(vmaf_args.fps_limit, FPS_LIMIT);
        assert_eq!(vmaf_args.first_input, String::from(TCP_LISTEN));
        assert_eq!(vmaf_args.second_input, args.first_input);
        assert_eq!(vmaf_args.output_args, String::from(NO_OUTPUT));
        assert_eq!(vmaf_args.is_vmaf, true);
        assert_eq!(vmaf_args.send_progress, false);
        assert_eq!(vmaf_args.report, true);
    }

    #[test]
    fn map_to_vmaf_to_string_test() {
        let vmaf_args = get_two_input_args().map_to_vmaf(FPS_LIMIT);
        assert_eq!(vmaf_args.to_string(),
                   format!("-y -report -r {} -i {} -r {} -i 1080-60.y4m -filter_complex libvmaf='n_threads={}:n_subsample=5' -f null -", FPS_LIMIT, TCP_LISTEN, FPS_LIMIT, num_cpus::get().to_string())
        );
    }

    #[test]
    fn vaapi_encode_initializes_device_and_uploads_frames() {
        let args = FfmpegArgs::build_ffmpeg_args(
            INPUT_ONE.to_string(),
            "h264_vaapi".to_string(),
            &"-rc_mode CBR -profile:v high".to_string(),
            BITRATE,
            false,
            false,
            "/dev/dri/renderD129".to_string(),
        );

        assert_eq!(
            args.to_string(),
            "-progress tcp://localhost:1234 -stats_period 0.5 -y -init_hw_device vaapi=va:/dev/dri/renderD129 -filter_hw_device va -i 1080-60.y4m -vf format=nv12,hwupload -b:v 6M -c:v h264_vaapi -rc_mode CBR -profile:v high -f null -"
        );
    }

    #[test]
    fn vaapi_ten_bit_encode_uploads_p010_frames() {
        let args = FfmpegArgs::build_ffmpeg_args(
            INPUT_ONE.to_string(),
            "hevc_vaapi".to_string(),
            &"-rc_mode CBR -profile:v main10".to_string(),
            BITRATE,
            false,
            true,
            "/dev/dri/renderD128".to_string(),
        );

        assert!(args.to_string().contains("-vf format=p010,hwupload"));
        assert!(!args.to_string().contains("-pix_fmt yuv420p10le"));
    }

    #[test]
    fn av1_vaapi_encode_uses_main_profile_and_hardware_upload() {
        let args = FfmpegArgs::build_ffmpeg_args(
            INPUT_ONE.to_string(),
            "av1_vaapi".to_string(),
            &"-rc_mode CBR -profile:v main".to_string(),
            BITRATE,
            false,
            false,
            "/dev/dri/renderD128".to_string(),
        );

        assert!(args.to_string().contains("-vf format=nv12,hwupload"));
        assert!(args
            .to_string()
            .contains("-c:v av1_vaapi -rc_mode CBR -profile:v main"));
    }

    #[test]
    fn vaapi_decode_selects_requested_device() {
        let args = FfmpegArgs::build_ffmpeg_args(
            INPUT_ONE.to_string(),
            "h264_vaapi".to_string(),
            &String::new(),
            BITRATE,
            true,
            false,
            "/dev/dri/renderD129".to_string(),
        );

        assert_eq!(
            args.to_string(),
            "-progress tcp://localhost:1234 -stats_period 0.5 -y -hwaccel vaapi -hwaccel_device /dev/dri/renderD129 -i 1080-60.y4m -f null -"
        );
    }

    fn get_one_input_args() -> FfmpegArgs {
        let args = Cli {
            encoder: ENCODER.to_string(),
            bitrate: BITRATE,
            check_quality: false,
            detect_overload: false,
            source_file: INPUT_ONE.to_string(),
            test_run: false,
            max_bitrate_permutation: None,
            allow_duplicate_scores: false,
            verbose: false,
            list_supported_encoders: false,
        };

        return FfmpegArgs::build_ffmpeg_args(
            args.source_file,
            args.encoder,
            &ENCODER_ARGS.to_string(),
            args.bitrate,
            false,
            false,
            String::from("/dev/dri/renderD128"),
        );
    }

    fn get_two_input_args() -> FfmpegArgs {
        let mut args = get_one_input_args();
        args.second_input = INPUT_TWO.to_string();
        return args;
    }
}
