use geometry::Cell;
use shared::ShipId;
use views::{EntityId, KeyedSource};

#[derive(Debug, Clone, Default)]
pub struct ShipPositions {
    positions: [Option<Cell>; 6], //6 ships in total
}

impl KeyedSource for ShipPositions {
    type Key = ShipId;
    type Value = Option<Cell>;

    fn get(&self, key: ShipId) -> &Option<Cell> {
        &self.positions[key.index()]
    }

    fn iter(&self) -> Box<dyn Iterator<Item = (ShipId, &Option<Cell>)> + '_> {
        Box::new(
            self.positions
                .iter()
                .enumerate()
                .map(|(i, p)| (ShipId::from_index(i), p)),
        )
    }
}
