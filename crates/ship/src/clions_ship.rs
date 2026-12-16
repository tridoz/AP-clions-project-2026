use geometry::Cell;
use islandtrait::island::IslandResponse;

//yet to add Delivered
use messages::harness_prelude::{CommsOutcome, ShipChannelManager, ShipMessageManager};
use messages::messages::info_types::Action;
use messages::messages::message_types::{AdmiraltyToShip, ShipToAdmiralty};
use shared::{Params, Round, Seed, ShipId, TurnToken};
use ship_trait::ship_trait;

use clions_map::clions_map::ClionsMap;

use views::{Event, Rejection, ShipStatus, ShipView};

use crate::decision::Decision;
use crate::ship_memory::ShipMemory;
use crate::tracker::Tracker;

use crate::magi_system_2::controller::Controller;

//these 4 are fixed throught the entire game
#[derive(Clone)]
struct GameConfig {
    id: ShipId,
    params: Params,
    map: ClionsMap,
    weather_seed: Seed,
}

//these are volatile during the game
struct ShipState {
    memory: ShipMemory,
    tracker: Tracker,
    hostiles: Vec<Cell>,
    last_rejection_reason: Option<Rejection>,
}

//while shipTrait is still missing from common code we make the struct ourselves
pub struct ClionsShip {
    channels: ShipChannelManager<ClionsMap>,
    memory: Option<ShipMemory>,
    controller: Controller,
    configs: Option<GameConfig>,
}

impl ClionsShip {
    //for sending outbound messages.
    fn submit(&self, round: Round, token: TurnToken, action: Action) {
        let msg = ShipToAdmiralty::Submit {
            round,
            token,
            action,
            outbox: Vec::new(),
        };

        let _ = self.channels.send_to_admiralty(msg);
    }
}

impl ship_trait::ShipTrait<ClionsMap> for ClionsShip {
    //initializing the ship, populating the struct with the passed channels endpoints
    fn new(channels: ShipChannelManager<ClionsMap>) -> Self {
        let mut controller = Controller::new();

        controller.enable_gui();

        Self {
            channels,
            memory: None,
            controller,
            configs: None,
        }
    }

    fn run(&mut self) {
        //wait for first message

        let msg = match self.channels.receive_from_admiralty() {
            CommsOutcome::Success(Some(msg)) => msg,
            CommsOutcome::Success(None) | CommsOutcome::Full | CommsOutcome::TimeOut | CommsOutcome::NonExistent => {
                return;
            }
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

        self.configs = Some(config);

        //initializing an instance of ship_memory struct
        //and tracker
        let mut tracker = Tracker::new(&self.configs.as_ref().unwrap().map);

        //game loop, routes each incoming message
        while let CommsOutcome::Success(Some(msg)) = self.channels.receive_from_admiralty() {
            match msg {
                AdmiraltyToShip::GameOver { .. } => return,

                AdmiraltyToShip::RoundOpen { round, token, view, .. } => {
                    // On first round creates the memory.
                    if self.memory.is_none() {
                        self.memory = create_memory(&view);
                    }

                    // Updates memory and tracker on all rounds.
                    if let Some(mem) = &mut self.memory {
                        update_memory(mem, &mut tracker, &view);
                    }

                    let config = self.configs.as_ref().unwrap();

                    let optimal_action = self.controller.get_optimal_move(
                        self.memory.as_ref().unwrap(),
                        &tracker,
                        &view,
                        &config.params,
                        &config.map,
                        config.id,
                        config.weather_seed,
                        round,
                    );

                    self.submit(round, token, to_action(optimal_action));
                }

                AdmiraltyToShip::RoundResult {
                    round,
                    events,
                    rejected,
                    ..
                } => {
                    self.controller.on_events(&events);

                    if let Some(memory) = self.memory.as_mut() {
                        read_events(memory, &events);

                        if let Some(rejection) = rejected {
                            self.controller.on_rejection(rejection, round, memory);
                        }
                    }
                }

                AdmiraltyToShip::Welcome { .. } => {}
            }
        }
    }
}

//only first round, builds memory
fn create_memory(view: &ShipView) -> Option<ShipMemory> {
    match view.ship_status {
        ShipStatus::Afloat { position, hull, .. } => Some(ShipMemory::new(position, hull)),
        ShipStatus::Sunk { .. } => None,
    }
}

//updates the memory according to ship_memory.rs structure
fn update_memory(memory: &mut ShipMemory, tracker: &mut Tracker, view: &ShipView) {
    //if the ship is still alive match from shipview
    let (position, hull, moored, owned_clues) = match &view.ship_status {
        ShipStatus::Afloat {
            position,
            hull,
            moored,
            owned_clues,
            ..
        } => (position, hull, moored, owned_clues),
        ShipStatus::Sunk { .. } => return,
    };
    //and pass them to the functions in ship_memory.rs
    memory.set_position(*position);
    memory.set_hull(*hull);
    if !*moored {
        memory.set_moored_island(None);
    }
    for &clue in owned_clues {
        //if clue wasn't yet added to memory and tracker, do so
        if !memory.clues().contains(&clue) {
            memory.add_clue(clue);
            tracker.use_clue(clue);
        }
    }
}

fn read_events(memory: &mut ShipMemory, events: &[Event]) {
    for event in events {
        match event {
            Event::Moored { island } => {
                memory.set_moored_island(Some(*island));
            }

            Event::Answered {
                island,
                answer: IslandResponse::NothingMore,
            } => {
                memory.add_visited_islands(*island);
            }

            _ => {}
        }
    }
}

//converts internal decision to protocol standard action
fn to_action(decision: Decision) -> Action {
    match decision {
        Decision::Move(cell) => Action::Move { to: cell },
        Decision::Moor(island) => Action::Moor { island },
        Decision::AskClue => Action::AskClue,
        Decision::Bombard(ship) => Action::Bombard { target: ship },
        Decision::Declare => Action::Declare,
        Decision::Hold => Action::Hold,
    }
}
//for now the decision is always hold, placeholder
fn decide(_memory: &ShipMemory, _tracker: &Tracker) -> Decision {
    Decision::Hold
}
