use super::*;

#[test]
fn frames_are_matted_within_the_side_with_their_aspect() {
    assert_eq!(matte_size(1920, 1080), (960, 540));
    assert_eq!(matte_size(1080, 1920), (540, 960));
    assert_eq!(matte_size(640, 360), (640, 360));
}

#[test]
fn the_model_input_is_padded_to_its_strides() {
    assert_eq!(padded((960, 540)), (960, 544));
    assert_eq!(padded((540, 960)), (544, 960));
}

#[test]
fn the_recurrent_states_follow_the_downsampled_input() {
    assert_eq!(
        state_shapes((960, 544)),
        vec![
            [1, 16, 136, 240],
            [1, 20, 68, 120],
            [1, 40, 34, 60],
            [1, 64, 17, 30]
        ]
    );
}

#[test]
fn needed_mask_skips_cached_frames_and_warms_up_before_missing_ones() {
    let hash = 0x7E57_3A77_E000_0099;
    let _ = std::fs::remove_dir_all(matte::matte_dir(hash));
    let tiny = matte::Matte {
        width: 1,
        height: 1,
        data: vec![255],
    };
    for f in 0..30 {
        if f != 25 {
            matte::write_matte(hash, f, &tiny).unwrap();
        }
    }
    let need = compute_needed_mask(hash, 0, 30, 0);
    let active: Vec<usize> = need
        .iter()
        .enumerate()
        .filter_map(|(i, &n)| n.then_some(i))
        .collect();
    assert_eq!(active, (17..=25).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(matte::matte_dir(hash));
}

#[test]
#[ignore]
fn verify_progetto11_clip3_no_dropouts() {
    let video = "/home/paolo/Scaricati/0399D3F9-E9BB-4D96-AA47-33C78A3E93CC.mp4";
    let models = "/home/paolo/.local/share/tandem/models";
    let hash = 0x10f4_4020_ce86_504a;
    let progress = Progress::default();
    let started = std::time::Instant::now();
    matte_media_range(
        Path::new(video),
        hash,
        (1731, 1908),
        4809,
        60.0,
        Path::new(models),
        &progress,
        &AtomicBool::new(false),
    )
    .unwrap();
    println!("clip3 (1731..1908) regenerated in {:?}", started.elapsed());
    for idx in (1731..1908).step_by(10) {
        let m = matte::load_matte(hash, idx).unwrap();
        let mx = *m.data.iter().max().unwrap();
        let fg = m.data.iter().filter(|&&v| v >= 128).count() as f64 * 100.0 / m.data.len() as f64;
        println!("f{idx:04}: max={mx:3} fg={fg:5.1}%");
        assert!(
            mx >= 250 && fg >= 20.0,
            "dropout at f{idx}: max={mx} fg={fg:.1}%"
        );
    }
}

/// `VV_MATTING_VIDEO=<file> VV_MATTING_MODELS=<dir>`: mattes the first two
/// seconds of a real video.
#[test]
#[ignore]
fn mattes_a_real_video() {
    let (Some(video), Some(models)) = (
        std::env::var_os("VV_MATTING_VIDEO"),
        std::env::var_os("VV_MATTING_MODELS"),
    ) else {
        return;
    };
    let hash = 0x7E57_3A77_E000_0002;
    let _ = std::fs::remove_dir_all(matte::matte_dir(hash));
    let progress = Progress::default();
    let started = std::time::Instant::now();
    matte_media(
        Path::new(&video),
        hash,
        60,
        30.0,
        Path::new(&models),
        &progress,
        &AtomicBool::new(false),
    )
    .unwrap();
    eprintln!("60 frames in {:?}", started.elapsed());
    assert!(matte::mattes_complete(hash));
    assert!(matte::load_matte(hash, 59).is_some());
    let _ = std::fs::remove_dir_all(matte::matte_dir(hash));
}
