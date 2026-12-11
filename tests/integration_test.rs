use sigmaos_dircolors::{build_ls_colors, shell_output};

#[test]
fn builds_colors() {
    let c = build_ls_colors();
    assert!(c.contains("di=01;34"));
    assert!(c.contains("*.tar=01;31"));
}

#[test]
fn shell_output_valid() {
    assert!(shell_output().starts_with("LS_COLORS="));
}
