//! `publish <url> <secs>`: one 2.5 Mbit/s live video, one group per second, random bytes as payload.
//! `view <url> <secs>`: watch it live; prints one CSV row per frame: arrival us, group, index, capture us.
use anyhow::{Context, Result, bail};
use moq_net::{Timescale, Timestamp, announce, frame::Frame, origin, track::{self, Range, Start}};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::time::{Instant, sleep, sleep_until, timeout};

const KEY: usize = 60_000;
const DELTA: usize = 8_707;

fn now_us() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros() as u64 }

fn payload(group: u64, index: u64) -> Vec<u8> {
    let mut b = vec![0u8; if index == 0 { KEY } else { DELTA }];
    rand::Rng::fill(&mut rand::rng(), &mut b[..]); // the relay has nothing it could read
    b[..8].copy_from_slice(&group.to_be_bytes());
    b[8..16].copy_from_slice(&index.to_be_bytes());
    b[16..24].copy_from_slice(&now_us().to_be_bytes());
    b
}

fn client() -> Result<moq_tokio::Client> {
    let mut c = moq_tokio::connect::Config::default();
    c.tls.insecure = Some(true); // the relay makes its own certificate inside this machine
    c.websocket.enabled = Some(false);
    if let Ok(v) = std::env::var("VERSION") { c.version = vec![v.parse().ok().context("version")?]; }
    Ok(c.init(Default::default())?)
}

async fn publish(url: url::Url, secs: u64) -> Result<()> {
    let origin = moq_tokio::origin::spawn();
    let route = origin.route("live/match", origin::RouteOptions::hidden())?;
    let info = track::Info::default().with_timescale(Timescale::MILLI);
    let track = route.broadcast().create_track("video", info).context("track exists")?;
    route.announce()?;
    let _session = client()?.with_publisher(&origin).connect(url).await?;
    let start = Instant::now();
    for g in 0..secs {
        let ts = |i: u64| Timestamp::from_millis(g * 1000 + i * 1000 / 30);
        sleep_until(start + Duration::from_secs(g)).await;
        let mut group = track.append_group(Frame::new(ts(0)?, payload(g, 0)))?;
        for i in 1..30 {
            sleep_until(start + Duration::from_micros(g * 1_000_000 + i * 1_000_000 / 30)).await;
            group.write_frame(Frame::new(ts(i)?, payload(g, i)))?;
        }
        group.finish()?;
    }
    sleep(Duration::from_secs(3)).await;
    Ok(())
}

async fn view(url: url::Url, secs: u64) -> Result<()> {
    let origin = moq_tokio::origin::spawn();
    let _session = client()?.with_subscriber(origin.clone()).connect(url).await?;
    let consumer = origin.consume();
    let mut announced = consumer.announced();
    let broadcast = loop {
        match announced.next().await.context("no broadcast")? {
            announce::Event::Present(u) => break consumer.request(&u.prefix, None).await?,
            _ => continue,
        }
    };
    // live edge; an older group stays worth waiting for until it is 1 s behind
    let live = Range::from(Start::Live { min: Some(Duration::ZERO), max: Some(Duration::from_secs(1)) });
    let mut track = broadcast.track("video")?.subscribe(track::Subscription::from(live)).await?;
    let mut readers = tokio::task::JoinSet::new();
    let _ = timeout(Duration::from_secs(secs), async {
        while let Ok(Some(mut group)) = track.recv_group().await {
            readers.spawn(async move {
                while let Ok(Some(f)) = group.read_frame().await {
                    let n = |a: usize| u64::from_be_bytes(f.payload[a..a + 8].try_into().unwrap());
                    println!("{},{},{},{}", now_us(), n(0), n(8), n(16));
                }
            });
        }
    }).await;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let (url, secs) = (a[2].parse()?, a[3].parse()?);
    match a[1].as_str() {
        "publish" => publish(url, secs).await,
        "view" => view(url, secs).await,
        other => bail!("unknown role {other}"),
    }
}
