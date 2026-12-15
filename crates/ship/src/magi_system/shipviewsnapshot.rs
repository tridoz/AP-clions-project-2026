use geometry::Cell;
use shared::ShipId;
use views::ShipStatus;
use views::ShipView;

pub struct ShipViewSnapshot {
    pub ship_positions: Vec<(ShipId, Option<Cell>)>,
    pub ship_status: ShipStatus,
}

impl ShipViewSnapshot {
    pub fn from_view(view: &ShipView) -> Self {
        Self {
            ship_positions: view
                .ship_position
                .iter()
                .map(|(id, position)| (id, *position))
                .collect(),
            ship_status: view.ship_status.clone(),
        }
    }
}
