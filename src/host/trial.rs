use std::thread;
use std::time::{Duration, Instant};

use super::{Appearance, Engine, Store};
use crate::spotify::Client;

const PATIENCE: Duration = Duration::from_mins(1);
const PAUSE: Duration = Duration::from_secs(1);
const CACHE_LIMIT: u32 = 500;

fn answers(store: &Store) -> bool {
    let client = Client::new(store.client());
    let deadline = Instant::now() + PATIENCE;
    while Instant::now() < deadline {
        match client.is_logged_in() {
            Ok(state) => { println!("connecté : {state}"); return true; }
            Err(error) => println!("{error}"),
        }
        thread::sleep(PAUSE);
    }
    false
}

#[test]
#[ignore = "télécharge et lance le lecteur officiel"]
fn the_official_player_answers_hidden_then_visible() {
    let Some(store) = Store::locate() else {
        panic!("aucun dossier de données");
    };
    let started = Instant::now();
    let prepared = store.prepare(|_| ());
    assert!(prepared.is_ok(), "{prepared:?}");
    println!("préparation : {:?}", started.elapsed());
    let started = Instant::now();
    let engine = match Engine::launch(&store.engine(), CACHE_LIMIT) {
        Ok(engine) => engine,
        Err(error) => panic!("{error}"),
    };
    thread::sleep(PAUSE * 5);
    println!("vivant : {:?}", engine.processes());
    assert!(answers(&store));
    println!("première réponse : {:?}", started.elapsed());
    println!("processus : {:?}", engine.processes());
    thread::sleep(PATIENCE / 6);
    assert!(engine.is_running());
    assert!(answers(&store));
    println!("mémoire : {} Mo", engine.memory() / 1_048_576);
    let started = Instant::now();
    engine.shut_down();
    println!("arrêt : {:?}", started.elapsed());
    assert!(!engine.is_running());
    assert!(super::platform::preferences().is_some_and(|file| file.is_file()));
    assert!(super::platform::cache_directory().is_some_and(|folder| folder.is_dir()));
    let relaunched = engine.relaunch(Appearance::Visible);
    assert!(relaunched.is_ok(), "{relaunched:?}");
    assert!(answers(&store));
    println!("mémoire visible : {} Mo", engine.memory() / 1_048_576);
    if let Ok(pause) = std::env::var("TRIAL_PAUSE") {
        thread::sleep(Duration::from_secs(pause.parse().unwrap_or_default()));
    }
    engine.shut_down();
    assert!(!engine.is_running());
    let settled = engine.relaunch(Appearance::Hidden);
    assert!(settled.is_ok(), "{settled:?}");
    assert!(answers(&store));
    thread::sleep(PATIENCE / 2);
    assert!(engine.is_running());
    assert!(answers(&store));
    println!("mémoire ensuite : {} Mo", engine.memory() / 1_048_576);
    engine.shut_down();
    assert!(!engine.is_running());
}
