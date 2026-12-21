use super::*;

fn luminance(c: Color32) -> f32 {
    let ch = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = luminance(a);
    let lb = luminance(b);
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[test]
fn primary_cta_meets_high_contrast_ratio() {
    assert!(contrast_ratio(ACCENT, ON_ACCENT) > 10.0);
    assert!(contrast_ratio(DESTRUCTIVE, ON_DESTRUCTIVE) > 4.5);
    assert!(contrast_ratio(BG_PANEL, TEXT_PRIMARY) > 10.0);
    assert!(contrast_ratio(BG_PANEL, TEXT_SECONDARY) > 5.0);
}

#[test]
fn spacing_follows_4px_grid() {
    for value in [SPACE_1, SPACE_2, SPACE_3, SPACE_4, SPACE_5, SPACE_6] {
        assert_eq!(value % 4.0, 0.0, "spacing {value} is not on 4px grid");
    }
    const {
        assert!(FONT_SMALL >= 11.0);
    }
}
