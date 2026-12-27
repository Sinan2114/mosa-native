use std::process::{Command, Output};

fn mosa(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mosa"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn an_error_reaches_the_terminal() {
    let folder = tempfile::tempdir().unwrap();
    let project = folder.path().join("Año 1");
    let project = project.to_str().unwrap();
    for (args, message) in [
        (&["picture", project, "a.png"][..], "Año 1"),
        (&[], "Usage: mosa picture"),
        (&["other"], "Usage: mosa picture"),
    ] {
        let output = mosa(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains(message), "{error}");
    }
}
