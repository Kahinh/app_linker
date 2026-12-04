use std::io::{Cursor, Read, Write};

use super::*;

#[test]
fn requests_round_trip() {
    let all = [
        Request::State,
        Request::Reload,
        Request::OpenFolder {
            folder: "jeux".into(),
        },
        Request::CloseFolder {
            folder: "jeux".into(),
        },
        Request::Pause,
        Request::Resume,
        Request::Activity,
    ];
    for request in all {
        let frame = encode(&request).map_err(|e| e.to_string());
        assert_eq!(
            frame.and_then(|f| decode(&f).map_err(|e| e.to_string())),
            Ok(request)
        );
    }
}

#[test]
fn state_is_readable_json() {
    let response = Response::State(State {
        paused: false,
        config_error: false,
        folders: vec![FolderState {
            id: "jeux".into(),
            phase: Phase::PendingClose,
            running: vec!["dofus".into()],
        }],
    });
    let frame = encode(&response).unwrap_or_default();
    let json = String::from_utf8_lossy(&frame[4..]).into_owned();
    assert_eq!(
        json,
        r#"{"protocol":1,"kind":"state","paused":false,"config_error":false,"folders":[{"id":"jeux","phase":"pending_close","running":["dofus"]}]}"#
    );
    assert_eq!(decode::<Response>(&frame).ok(), Some(response));
}

#[test]
fn activity_is_compact_json() {
    let response = Response::Activity {
        entries: vec![
            Activity {
                at: 1_700_000_000_000,
                what: ActivityKind::FolderOpened,
                name: "Jeux".into(),
                app: None,
                reason: None,
            },
            Activity {
                at: 1_700_000_001_000,
                what: ActivityKind::LaunchFailed,
                name: "Map".into(),
                app: Some("map".into()),
                reason: Some("introuvable".into()),
            },
        ],
    };
    let frame = encode(&response).unwrap_or_default();
    let json = String::from_utf8_lossy(&frame[4..]).into_owned();
    assert_eq!(
        json,
        r#"{"protocol":1,"kind":"activity","entries":[{"at":1700000000000,"what":"folder_opened","name":"Jeux"},{"at":1700000001000,"what":"launch_failed","name":"Map","app":"map","reason":"introuvable"}]}"#
    );
    assert_eq!(decode::<Response>(&frame).ok(), Some(response));
}

#[test]
fn optional_fields_may_be_missing() {
    let json = br#"{"protocol":1,"kind":"state","paused":true,"folders":[]}"#;
    let mut frame = u32::try_from(json.len())
        .unwrap_or(0)
        .to_le_bytes()
        .to_vec();
    frame.extend_from_slice(json);
    let state = decode::<Response>(&frame).ok();
    assert_eq!(
        state,
        Some(Response::State(State {
            paused: true,
            ..State::default()
        }))
    );
}

fn frame_of(json: &[u8]) -> Vec<u8> {
    let mut frame = u32::try_from(json.len())
        .unwrap_or(0)
        .to_le_bytes()
        .to_vec();
    frame.extend_from_slice(json);
    frame
}

#[test]
fn unknown_version_is_reported_before_the_body() {
    let frame = frame_of(br#"{"protocol":2,"kind":"something_new"}"#);
    assert!(matches!(decode::<Request>(&frame), Err(Error::Version(2))));
}

#[test]
fn malformed_frames_are_rejected() {
    assert!(matches!(
        decode::<Request>(&[1, 0]),
        Err(Error::Malformed(_))
    ));
    let mut wrong_length = frame_of(br#"{"protocol":1,"kind":"state"}"#);
    wrong_length[0] += 1;
    assert!(matches!(
        decode::<Request>(&wrong_length),
        Err(Error::Malformed(_))
    ));
    let unknown_kind = frame_of(br#"{"protocol":1,"kind":"format_disk"}"#);
    assert!(matches!(
        decode::<Request>(&unknown_kind),
        Err(Error::Malformed(_))
    ));
}

#[test]
fn oversized_messages_are_refused() {
    let huge = Request::OpenFolder {
        folder: "x".repeat(MAX_FRAME),
    };
    assert!(matches!(encode(&huge), Err(Error::Malformed(_))));
    let mut announced = Cursor::new(u32::MAX.to_le_bytes().to_vec());
    assert!(matches!(
        read_frame(&mut announced),
        Err(Error::Malformed(_))
    ));
}

/// Flux factice : lit la réponse préparée, garde ce qui est écrit.
struct Duplex {
    reply: Cursor<Vec<u8>>,
    written: Vec<u8>,
}

impl Read for Duplex {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.reply.read(buf)
    }
}

impl Write for Duplex {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.written.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn exchange_writes_one_frame_and_reads_the_reply() {
    let mut stream = Duplex {
        reply: Cursor::new(encode(&Response::Done).unwrap_or_default()),
        written: Vec::new(),
    };
    let response = exchange(&mut stream, &Request::Reload).ok();
    assert_eq!(response, Some(Response::Done));
    assert_eq!(
        decode::<Request>(&stream.written).ok(),
        Some(Request::Reload)
    );
}

#[test]
fn exchange_reports_a_closed_pipe() {
    let mut stream = Duplex {
        reply: Cursor::new(Vec::new()),
        written: Vec::new(),
    };
    assert!(matches!(
        exchange(&mut stream, &Request::State),
        Err(Error::Io(_))
    ));
}
