use super::*;

fn tone(freq: f32, secs: f32, amplitude: f32, rate: u32) -> Vec<f32> {
    (0..(secs * rate as f32) as usize)
        .map(|i| amplitude * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin())
        .collect()
}

#[test]
fn one_value_per_hundredth_of_a_second() {
    let mut follower = EnvelopeFollower::new(22_050);
    follower.push(&tone(440.0, 2.0, 0.5, 22_050));
    assert!((follower.seconds() - 2.0).abs() < 0.02);
    let envelope = follower.finish();
    assert!((envelope.band(Band::All).len() as f64 - 2.0 * RATE).abs() <= 1.0);
}

#[test]
fn a_low_tone_lands_in_the_bass_band() {
    let rate = 22_050;
    let mut samples = vec![0.0; rate as usize];
    samples.extend(tone(60.0, 1.0, 0.8, rate));
    samples.extend(tone(6000.0, 1.0, 0.8, rate));
    let mut follower = EnvelopeFollower::new(rate);
    follower.push(&samples);
    let e = follower.finish();
    assert!(e.at(Band::All, 0.5) < 0.01);
    assert!(e.at(Band::Bass, 1.6) > 0.8);
    assert!(e.at(Band::High, 1.6) < 0.2);
    assert!(e.at(Band::High, 2.6) > 0.8);
    assert!(e.at(Band::Bass, 2.6) < 0.2);
}

#[test]
fn silence_normalizes_to_zero() {
    let mut follower = EnvelopeFollower::new(22_050);
    follower.push(&[0.0; 4410]);
    let e = follower.finish();
    assert!(e.band(Band::Mid).iter().all(|v| *v == 0.0));
    assert_eq!(Envelope::default().at(Band::All, 1.0), 0.0);
}
