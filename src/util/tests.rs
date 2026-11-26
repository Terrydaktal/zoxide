use super::*;

#[cfg(all(test, unix))]
mod preview_tests {
    use super::{Fzf, FzfChild};
    use std::process::{Command, Stdio};

    #[test]
    fn filesystem_preview_is_hidden_until_explicitly_requested() {
        let mut fzf = Fzf::new().unwrap();
        fzf.enable_preview();
        let args: Vec<_> = fzf.0.get_args().map(|arg| arg.to_str().unwrap()).collect();
        assert!(args.contains(&"--preview-window=down,30%,sharp,hidden"));
        assert!(args.contains(&"--bind=ctrl-p:toggle-preview"));
    }

    #[test]
    fn formatted_rows_preserve_bytes_and_stream_each_row() {
        let child =
            Command::new("cat").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut fzf = FzfChild { child, row: Vec::new() };
        assert!(fzf.write_row("first\t/a path").unwrap().is_none());
        assert!(fzf.write_row("second\t/\u{e9}l\u{e9}phant").unwrap().is_none());
        assert!(fzf.write_row("").unwrap().is_none());
        assert_eq!(fzf.wait().unwrap(), "first\t/a path\0second\t/\u{e9}l\u{e9}phant\0\0");
    }

    #[test]
    fn early_picker_exit_still_returns_its_selection() {
        let child = Command::new("sh")
            .args(["-c", "printf selected"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut fzf = FzfChild { child, row: Vec::new() };
        let stdin = fzf.child.stdin.take();
        fzf.child.wait().unwrap();
        fzf.child.stdin = stdin;
        assert_eq!(fzf.write_row("ignored").unwrap(), Some("selected".to_owned()));
    }

    #[test]
    fn a_single_row_is_available_before_the_next_write() {
        use std::io::Read;
        use std::{sync::mpsc, thread, time::Duration};

        let child =
            Command::new("cat").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut fzf = FzfChild { child, row: Vec::new() };
        let mut stdout = fzf.child.stdout.take().unwrap();
        let (sender, receiver) = mpsc::channel();
        let reader = thread::spawn(move || {
            let mut bytes = [0; 6];
            stdout.read_exact(&mut bytes).unwrap();
            sender.send((bytes, stdout)).unwrap();
        });
        assert!(fzf.write_row("first").unwrap().is_none());
        let (bytes, stdout) = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(&bytes, b"first\0");
        fzf.child.stdout = Some(stdout);
        reader.join().unwrap();
        assert_eq!(fzf.wait().unwrap(), "");
    }
}

#[cfg(test)]
mod bounded_read_tests {
    use super::*;

    #[test]
    fn reads_include_one_oversize_sentinel_without_consuming_the_file() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("bounded");
        fs::write(&path, b"abcdef").unwrap();
        for (limit, expected) in [
            (0, b"a".as_slice()),
            (3, b"abcd".as_slice()),
            (6, b"abcdef".as_slice()),
            (20, b"abcdef".as_slice()),
        ] {
            assert_eq!(read_bounded(&path, limit).unwrap(), expected);
        }
        assert_eq!(fs::read(&path).unwrap(), b"abcdef");
        assert_eq!(
            read_bounded(root.path().join("missing"), 3).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
    }
}
