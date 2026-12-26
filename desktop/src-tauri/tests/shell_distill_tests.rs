use super::distill;

#[test]
fn keeps_only_last_state_of_progress_bars() {
    let raw = "Downloading 10%\rDownloading 55%\rDownloading 100%\ndone";
    assert_eq!(distill(raw), "Downloading 100%\ndone");
}

#[test]
fn collapses_identical_consecutive_lines_with_counter() {
    let raw = "warn: x\nwarn: x\nwarn: x\nerror: y";
    assert_eq!(distill(raw), "warn: x  (×3)\nerror: y");
}

#[test]
fn does_not_collapse_non_consecutive_repeats() {
    let raw = "a\nb\na";
    assert_eq!(distill(raw), "a\nb\na");
}

#[test]
fn squeezes_blank_line_runs_into_one() {
    let raw = "a\n\n\n\nb";
    assert_eq!(distill(raw), "a\n\nb");
}

#[test]
fn shortens_giant_lines_but_keeps_both_ends() {
    let raw = format!("{}{}{}", "S".repeat(1_500), "M".repeat(5_000), "E".repeat(1_500));
    let out = distill(&raw);
    assert!(out.starts_with(&"S".repeat(1_200)));
    assert!(out.ends_with(&"E".repeat(400)));
    assert!(out.contains("chars]"));
    assert!(out.chars().count() < 2_100);
}

#[test]
fn leaves_short_plain_output_untouched() {
    let raw = "line one\nline two";
    assert_eq!(distill(raw), raw);
}
