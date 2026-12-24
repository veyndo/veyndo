//! Fixed rules with a start value: which role acts next and what it does. The same start value, the same steps.
use super::roles::Role;
use super::world::{Amount, Move};
use serde::{Deserialize, Serialize};

/// Numbers that follow from the start value and the position in the run alone (SplitMix64), so a run that
/// continues after a break draws the same numbers as one without.
pub struct Draw(u64);

impl Draw {
    /// The numbers of one step.
    pub fn at(seed: u64, step: usize) -> Self {
        let mut draw = Self(seed);
        let base = draw.next();
        Self(base ^ (step as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number below `count`; zero when there is nothing to choose from.
    pub fn below(&mut self, count: u64) -> u64 {
        if count == 0 { 0 } else { self.next() % count }
    }

    /// Whose turn it is among the roles that can act.
    pub fn role(&mut self, able: &[Role]) -> Option<Role> {
        let count = able.len() as u64;
        able.get(self.below(count) as usize).copied()
    }

    /// What the role does, with an amount from the allowed range.
    pub fn choose(&mut self, moves: &[Move]) -> Option<Choice> {
        let picked = moves.get(self.below(moves.len() as u64) as usize)?;
        Some(Choice {
            amount: picked.amount.map(|range| self.amount(range)),
            step: picked.clone(),
        })
    }

    fn amount(&mut self, range: Amount) -> i64 {
        range.nth(self.below(range.count()))
    }
}

/// The move a role takes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// The operation and what it acts on.
    pub step: Move,
    /// The amount, for a move that has one.
    pub amount: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::super::roles::Operation;
    use super::super::world::Unit;
    use super::*;

    fn moves() -> Vec<Move> {
        let deposit = Amount {
            unit: Unit::Minor,
            min: 2_000,
            max: 20_000,
            step: 500,
        };
        vec![
            Move::on(Operation::OrderShip, "order-1"),
            Move::with(Operation::RentalOpen, "order-1", deposit),
            Move::on(Operation::DeliveryConfirm, "order-2"),
        ]
    }

    fn sequence(seed: u64) -> Vec<(Option<Role>, Option<Choice>)> {
        (0..64)
            .map(|step| {
                let mut draw = Draw::at(seed, step);
                (draw.role(&Role::ALL), draw.choose(&moves()))
            })
            .collect()
    }

    #[test]
    fn the_same_start_value_gives_the_same_steps_and_another_one_does_not() {
        assert_eq!(sequence(7), sequence(7));
        assert_ne!(sequence(7), sequence(8));
        assert_ne!(sequence(0), sequence(1));
    }

    #[test]
    fn every_role_and_every_move_gets_its_turn_and_amounts_stay_on_their_steps() {
        let taken = sequence(3);
        for role in Role::ALL {
            assert!(taken.iter().any(|(r, _)| *r == Some(role)), "{role:?}");
        }
        for wanted in moves() {
            assert!(
                taken
                    .iter()
                    .any(|(_, c)| c.as_ref().is_some_and(|c| c.step == wanted))
            );
        }
        for choice in taken.into_iter().filter_map(|(_, choice)| choice) {
            match (choice.step.amount, choice.amount) {
                (Some(range), Some(amount)) => assert!(range.admits(amount), "{amount}"),
                (None, None) => {}
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn nobody_and_nothing_to_choose_from_is_no_choice() {
        let mut draw = Draw::at(1, 1);
        assert_eq!(draw.role(&[]), None);
        assert_eq!(draw.choose(&[]), None);
    }
}
