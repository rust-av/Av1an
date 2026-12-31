use std::collections::HashMap;

use andean_condor::{
    ffmpeg::FFPixelFormat,
    models::{
        encoder::{Encoder, EncoderBase},
        input::{ImportMethod, Input},
        sequence::scene_concatenator::{
            ConcatMethod, FfmpegConfig,
            ffmpeg::{FfmpegConfigError, FfmpegTrack, FfmpegTrackOptions},
        },
    },
    utils::cancellation::Cancellation,
};
use california_condor::{
    run_condor,
    test_helpers::{TestVideo, default_config},
};

/// The encoder binary does not exist, so reaching the encode reports that instead.
#[test]
fn invalid_concatenation_settings_are_rejected_before_encoding() {
    let temp = tempfile::tempdir().expect("job");
    let path = temp.path().join("clip.mkv");
    let status = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", "color=size=64x64:rate=24"])
        .args(["-frames:v", "4", "-c:v", "ffv1"])
        .arg(&path)
        .status()
        .expect("ffmpeg");
    assert!(status.success());
    let video = TestVideo {
        path: path.clone(),
        width: 64,
        height: 64,
        frames: 4,
        fps_rational: (24, 1),
        format: FFPixelFormat::YUV420P,
        scenes: vec![(0, 4)],
    };
    let mut config = default_config(&video, &temp.path().join("out.mkv"), temp.path());
    config.condor.input = Input::Video {
        path,
        import_method: ImportMethod::FFMS2 {
            index: None,
            cache_path: None,
        },
        filters: vec![],
    };
    config.condor.encoder = Encoder::default_from_base(&EncoderBase::X264, false);
    config.condor.encoder.set_executable(Some(temp.path().join("missing-encoder")));
    config.condor.scenes = video.mock_scenes(&config.condor.encoder);
    config.condor.sequence_config.parallel_encoder.workers = Some(1);
    config.condor.sequence_config.scene_concatenator.method = ConcatMethod::FFmpeg(FfmpegConfig {
        tracks: Some(HashMap::from([(
            1,
            FfmpegTrack::Audio(FfmpegTrackOptions {
                copy: true,
                codec: None,
                filter: None,
                parameters: HashMap::from([("b:a".to_owned(), "128k".to_owned())]),
            }),
        )])),
        ..FfmpegConfig::default()
    });

    let error = run_condor(
        &config,
        &temp.path().join("condor.json"),
        true,
        Cancellation::default(),
    )
    .expect_err("the parameter key has no leading dash");
    assert!(
        matches!(
            error.downcast_ref::<FfmpegConfigError>(),
            Some(FfmpegConfigError::ParameterKeyWithoutDash { .. })
        ),
        "{error:#}"
    );
}
