use super::*;
use tokio::time::{Duration, timeout};

async fn read(stream: &mut BufReader<tokio::net::unix::OwnedReadHalf>) -> Vec<u8> {
    let mut response = Vec::new();
    timeout(Duration::from_secs(2), line(stream, &mut response))
        .await
        .unwrap()
        .unwrap();
    response
}

#[tokio::test]
async fn player_details_are_scoped_to_one_visit_and_never_expose_the_file() {
    let root =
        std::env::temp_dir().join(format!("halcyon-playback-{:x}", getrandom::u64().unwrap()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("LOCAL_FILENAME.mp3");
    std::fs::write(&path, b"fixture").unwrap();
    std::fs::write(
        path.with_extension("lrc"),
        b"[00:00]First\n[00:01]Second\n[00:02]Not displayed",
    )
    .unwrap();
    let local_track =
        lyrics::LocalTrack::from_uri(reqwest::Url::from_file_path(&path).unwrap().as_str());
    let owner = Owner::default();
    let mut snapshot = Snapshot {
        music: Some(Music {
            key: "track-1".into(),
            title: "Track".into(),
            artist: "Artist".into(),
            playing: true,
            play: true,
            pause: true,
            next: false,
            previous: false,
        }),
        quiet: Some(false),
        music_local: true,
        local_track,
        music_levels: true,
        ..Default::default()
    };
    owner.publish(snapshot.clone());
    let (server, client) = UnixStream::pair().unwrap();
    let (events, mut received) = mpsc::channel(4);
    let service = tokio::spawn(serve(
        server,
        owner.sender.subscribe(),
        owner.levels.clone(),
        events,
    ));
    let (read_half, mut output) = client.into_split();
    let mut input = BufReader::new(read_half);
    let encoded = read(&mut input).await;
    assert!(!String::from_utf8_lossy(&encoded).contains("LOCAL_FILENAME"));
    assert!(matches!(incoming(&encoded), Some(ClientEvent::Snapshot(_))));
    assert_eq!(owner.levels.receiver_count(), 0);
    let request = |key: Option<&str>| Command::InspectTrack {
        key: key.map(str::to_owned),
        lyrics_at: Some(500),
    };
    write(&mut output, &request(Some("track-1"))).await.unwrap();
    let lyrics = read(&mut input).await;
    let json = String::from_utf8_lossy(&lyrics);
    assert!(!json.contains("Not displayed") && !json.contains("LOCAL_FILENAME"));
    assert!(
        matches!(incoming(&lyrics),Some(ClientEvent::Player(media::Reply::Lyrics{lines:Some(v),..})) if v.line=="First" && v.next=="Second")
    );
    assert!(matches!(
        timeout(Duration::from_secs(2), received.recv())
            .await
            .unwrap(),
        Some(Event::PlayerVisibility)
    ));
    assert!(owner.player_visible());
    owner.audio(&[0.5; crate::tools::visualizer::BINS]);
    let frame = read(&mut input).await;
    assert!(
        frame.len() < 256
            && matches!(incoming(&frame),Some(ClientEvent::Player(media::Reply::Levels{bars,..})) if bars==[128;media::BARS])
    );
    snapshot.reduced_motion = true;
    owner.publish(snapshot.clone());
    assert!(matches!(
        incoming(&read(&mut input).await),
        Some(ClientEvent::Snapshot(_))
    ));
    assert!(matches!(
        timeout(Duration::from_secs(2), received.recv())
            .await
            .unwrap(),
        Some(Event::PlayerVisibility)
    ));
    assert!(!owner.player_visible());
    snapshot.quiet = Some(true);
    owner.publish(snapshot);
    assert!(matches!(
        incoming(&read(&mut input).await),
        Some(ClientEvent::Snapshot(_))
    ));
    write(&mut output, &request(Some("track-1"))).await.unwrap();
    write(&mut output, &Command::PinMusic).await.unwrap();
    assert!(matches!(
        timeout(Duration::from_secs(2), received.recv())
            .await
            .unwrap(),
        Some(Event::Command(Command::PinMusic))
    ));
    assert!(
        timeout(Duration::from_millis(180), input.fill_buf())
            .await
            .is_err()
    );
    drop(output);
    service.abort();
    let _ = service.await;
    std::fs::remove_dir_all(root).unwrap();
}
