use crossbeam_channel::{Receiver, Sender};
use geometry::{Cell, DefaultMap};
use islandtrait::island::IslandResponse;
use messages::messages::info_types::{Action, Delivered};
use messages::messages::message_types::{AdmiraltyToShip, ShipToAdmiralty};
use shared::{Params, Round, Seed, ShipId, TurnToken};
use views::{Event, Rejection, ShipStatus, ShipView};

use crate::decision::Decision;
use crate::ship_memory::ShipMemory;
use crate::tracker::Tracker;


    //these 4 are fixed throught the entire game
struct GameConfig {
    id: ShipId,
    params: Params,
    map: DefaultMap,
    weather_seed: Seed,
}

    //these are volatile during the game
struct RoundState{
    memory: ShipMemory,
    tracker: Tracker,
    hostiles: Vec<Cell>,
    last_rejection_reason: Option<Rejection>,
}

//while shipTrait is still missing from common code we make the struct ourselves
pub struct ClionsShip {
    rx: Receiver<AdmiraltyToShip<DefaultMap>>,
    tx: Sender<ShipToAdmiralty>,
}




impl ClionsShip {
    //initializing the ship, populating the struct with the passed channels endpoints
    pub fn new(rx: Receiver<AdmiraltyToShip<DefaultMap>>, tx: Sender<ShipToAdmiralty>) -> Self {
        Self { rx, tx }
    }

    pub fn run(&mut self) {
        //first message => temporary msg
        let Ok(msg) = self.rx.recv() else {
            return;
        };
        //first message is always a welcome according to spec
        let config = match msg {
            AdmiraltyToShip::Welcome {
                ship,
                params,
                map,
                weather_seed,
                ..
            } => GameConfig {
                id: ship,
                params,
                map,
                weather_seed,
            },
            _ => return,
        };
        //game loop, routes each incoming message
        while let Ok(msg) = self.rx.recv() {
            match msg {
                AdmiraltyToShip::GameOver { .. } => return,
                AdmiraltyToShip::RoundOpen { round, token, .. } => {
                    //for now only sends hold
                    self.submit(round, token, Action::Hold);
                }
                AdmiraltyToShip::RoundResult { .. } | AdmiraltyToShip::Welcome { .. } => {}
            }
        }
    }


    //for sending outbound messages.
    fn submit(&self, round: Round, token: TurnToken, action: Action) {
        let msg = ShipToAdmiralty::Submit {round, token, action, outbox: Vec::new(),};
        let _ = self.tx.try_send(msg);
    }

}
