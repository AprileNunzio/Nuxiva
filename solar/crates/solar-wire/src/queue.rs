use std::collections::VecDeque;

use solar_domain::{SolarError, SolarResult};

use crate::frame::{Class, Frame};

const PER_CLASS: usize = 256;

#[derive(Debug, Default)]
pub struct SendQueue {
    lanes: [VecDeque<Frame>; 4],
}

impl SendQueue {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, frame: Frame) -> SolarResult<()> {
        let lane = self
            .lanes
            .get_mut(frame.class as usize)
            .ok_or_else(|| SolarError::invalid("solar.error.wire.class"))?;
        if lane.len() >= PER_CLASS {
            if frame.class == Class::Alarm {
                lane.pop_front();
            } else {
                return Err(SolarError::limit("solar.error.wire.queue_full"));
            }
        }
        lane.push_back(frame);
        Ok(())
    }

    pub fn pop(&mut self) -> Option<Frame> {
        self.lanes.iter_mut().rev().find_map(VecDeque::pop_front)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.lanes.iter().map(VecDeque::len).sum()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
