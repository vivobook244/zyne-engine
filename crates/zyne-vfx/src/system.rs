//! Effect instance ownership and explicit lifecycle operations.
use crate::{ParticleEmitterConfig, VfxEffectDefinition};
use std::fmt;

/// Stable runtime identity for one spawned effect instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VfxInstanceId(u64);

impl VfxInstanceId {
    /// Returns the monotonic numeric identity.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Errors produced by effect-instance lifecycle operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VfxSystemError {
    /// An origin component is NaN or infinite.
    InvalidOrigin { axis: usize },
    /// The system cannot allocate another unique effect identity.
    InstanceIdExhausted,
    /// The requested effect identity is not active in this system.
    UnknownInstance { id: VfxInstanceId },
    /// The requested emitter index does not exist in the effect.
    EmitterIndexOutOfBounds { index: usize },
    /// Adding the requested burst would overflow the pending request count.
    BurstCountOverflow,
}

impl fmt::Display for VfxSystemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOrigin { axis } => {
                write!(f, "effect origin component {axis} must be finite")
            }
            Self::InstanceIdExhausted => {
                f.write_str("VFX effect instance identity space is exhausted")
            }
            Self::UnknownInstance { id } => {
                write!(f, "VFX effect instance {} is not active", id.get())
            }
            Self::EmitterIndexOutOfBounds { index } => {
                write!(f, "VFX emitter index {index} does not exist")
            }
            Self::BurstCountOverflow => {
                f.write_str("pending VFX burst request count would overflow")
            }
        }
    }
}
impl std::error::Error for VfxSystemError {}

#[derive(Debug, Clone, PartialEq)]
struct EmitterInstance {
    _config: ParticleEmitterConfig,
    origin: [f32; 3],
    pending_burst_count: u64,
}
#[derive(Debug, Clone, PartialEq)]
struct EffectInstance {
    id: VfxInstanceId,
    emitters: Vec<EmitterInstance>,
}

/// Owns active effect instances in stable insertion order.
/// Burst requests are queued here but consumed by the later spawning slice.
#[derive(Debug)]
pub struct VfxSystem {
    instances: Vec<EffectInstance>,
    next_instance_id: u64,
}

impl Default for VfxSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl VfxSystem {
    /// Creates an empty system. The first allocated identity is 1.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            instances: Vec::new(),
            next_instance_id: 1,
        }
    }

    /// Spawns a validated definition; all emitters begin at the supplied origin.
    ///
    /// # Errors
    /// Returns an error for a non-finite origin or exhausted identity space.
    pub fn spawn_effect(
        &mut self,
        definition: &VfxEffectDefinition,
        origin: [f32; 3],
    ) -> Result<VfxInstanceId, VfxSystemError> {
        validate_origin(origin)?;
        let next_id = self
            .next_instance_id
            .checked_add(1)
            .ok_or(VfxSystemError::InstanceIdExhausted)?;
        let id = VfxInstanceId(self.next_instance_id);
        let emitters = definition
            .emitters()
            .iter()
            .copied()
            .map(|config| EmitterInstance {
                _config: config,
                origin,
                pending_burst_count: 0,
            })
            .collect();
        self.instances.push(EffectInstance { id, emitters });
        self.next_instance_id = next_id;
        Ok(id)
    }

    /// Updates one emitter origin without changing other emitters.
    ///
    /// # Errors
    /// Returns an error for an invalid origin, unknown effect, or invalid emitter index.
    pub fn set_emitter_origin(
        &mut self,
        id: VfxInstanceId,
        emitter_index: usize,
        origin: [f32; 3],
    ) -> Result<(), VfxSystemError> {
        validate_origin(origin)?;
        let instance = self
            .find_instance_mut(id)
            .ok_or(VfxSystemError::UnknownInstance { id })?;
        let emitter = instance.emitters.get_mut(emitter_index).ok_or(
            VfxSystemError::EmitterIndexOutOfBounds {
                index: emitter_index,
            },
        )?;
        emitter.origin = origin;
        Ok(())
    }

    /// Queues particles for the emitter's next simulation step.
    ///
    /// # Errors
    /// Returns an error for an unknown effect, invalid emitter index, or count overflow.
    pub fn request_burst(
        &mut self,
        id: VfxInstanceId,
        emitter_index: usize,
        count: u64,
    ) -> Result<(), VfxSystemError> {
        let instance = self
            .find_instance_mut(id)
            .ok_or(VfxSystemError::UnknownInstance { id })?;
        let emitter = instance.emitters.get_mut(emitter_index).ok_or(
            VfxSystemError::EmitterIndexOutOfBounds {
                index: emitter_index,
            },
        )?;
        emitter.pending_burst_count = emitter
            .pending_burst_count
            .checked_add(count)
            .ok_or(VfxSystemError::BurstCountOverflow)?;
        Ok(())
    }

    /// Removes an effect and all state it owns. Returns false if it was absent.
    pub fn remove_effect(&mut self, id: VfxInstanceId) -> bool {
        let Some(index) = self.instances.iter().position(|instance| instance.id == id) else {
            return false;
        };
        self.instances.remove(index);
        true
    }

    /// Removes all active effects without resetting the identity sequence.
    pub fn clear(&mut self) {
        self.instances.clear();
    }

    /// Returns the number of active effect instances.
    #[must_use]
    pub fn active_effect_count(&self) -> usize {
        self.instances.len()
    }

    /// Returns whether an effect identity is active.
    #[must_use]
    pub fn contains(&self, id: VfxInstanceId) -> bool {
        self.instances.iter().any(|instance| instance.id == id)
    }

    /// Returns the emitter count for an active effect.
    #[must_use]
    pub fn emitter_count(&self, id: VfxInstanceId) -> Option<usize> {
        self.instances
            .iter()
            .find(|instance| instance.id == id)
            .map(|instance| instance.emitters.len())
    }

    /// Returns an emitter's current origin, if it exists.
    #[must_use]
    pub fn emitter_origin(&self, id: VfxInstanceId, index: usize) -> Option<[f32; 3]> {
        self.instances
            .iter()
            .find(|instance| instance.id == id)
            .and_then(|instance| instance.emitters.get(index))
            .map(|emitter| emitter.origin)
    }

    /// Returns the queued burst count for an emitter, if it exists.
    #[must_use]
    pub fn pending_burst_count(&self, id: VfxInstanceId, index: usize) -> Option<u64> {
        self.instances
            .iter()
            .find(|instance| instance.id == id)
            .and_then(|instance| instance.emitters.get(index))
            .map(|emitter| emitter.pending_burst_count)
    }

    fn find_instance_mut(&mut self, id: VfxInstanceId) -> Option<&mut EffectInstance> {
        self.instances.iter_mut().find(|instance| instance.id == id)
    }
}

fn validate_origin(origin: [f32; 3]) -> Result<(), VfxSystemError> {
    for (axis, value) in origin.into_iter().enumerate() {
        if !value.is_finite() {
            return Err(VfxSystemError::InvalidOrigin { axis });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{VfxInstanceId, VfxSystem, VfxSystemError};
    use crate::{ParticleEmitterConfig, ParticleEmitterSettings, VfxEffectDefinition};

    fn definition() -> VfxEffectDefinition {
        let a = ParticleEmitterConfig::new(ParticleEmitterSettings::default()).unwrap();
        let b = ParticleEmitterConfig::new(ParticleEmitterSettings {
            spawn_rate: 20.0,
            ..ParticleEmitterSettings::default()
        })
        .unwrap();
        VfxEffectDefinition::new(vec![a, b]).unwrap()
    }

    #[test]
    fn default_system_starts_identity_sequence_at_one() {
        let mut system = VfxSystem::default();
        assert_eq!(
            system.spawn_effect(&definition(), [0.0; 3]).unwrap().get(),
            1
        );
    }

    #[test]
    fn spawn_allocates_monotonic_id_and_preserves_emitters() {
        let mut system = VfxSystem::new();
        let id = system.spawn_effect(&definition(), [1.0, 2.0, 3.0]).unwrap();
        assert_eq!(id.get(), 1);
        assert_eq!(system.emitter_count(id), Some(2));
        assert_eq!(system.emitter_origin(id, 1), Some([1.0, 2.0, 3.0]));
    }

    #[test]
    fn invalid_origin_does_not_allocate_id() {
        let mut system = VfxSystem::new();
        assert_eq!(
            system.spawn_effect(&definition(), [0.0, f32::NAN, 0.0]),
            Err(VfxSystemError::InvalidOrigin { axis: 1 })
        );
        assert_eq!(
            system.spawn_effect(&definition(), [0.0; 3]).unwrap().get(),
            1
        );
    }

    #[test]
    fn emitter_origin_update_is_isolated_and_validated() {
        let mut system = VfxSystem::new();
        let id = system.spawn_effect(&definition(), [0.0; 3]).unwrap();
        system.set_emitter_origin(id, 1, [4.0, 5.0, 6.0]).unwrap();
        assert_eq!(system.emitter_origin(id, 0), Some([0.0; 3]));
        assert_eq!(system.emitter_origin(id, 1), Some([4.0, 5.0, 6.0]));
        assert_eq!(
            system.set_emitter_origin(id, 0, [f32::INFINITY, 0.0, 0.0]),
            Err(VfxSystemError::InvalidOrigin { axis: 0 })
        );
        assert_eq!(system.emitter_origin(id, 0), Some([0.0; 3]));
    }

    #[test]
    fn burst_requests_accumulate_with_checked_arithmetic() {
        let mut system = VfxSystem::new();
        let id = system.spawn_effect(&definition(), [0.0; 3]).unwrap();
        system.request_burst(id, 0, 5).unwrap();
        system.request_burst(id, 0, 7).unwrap();
        assert_eq!(system.pending_burst_count(id, 0), Some(12));
        assert_eq!(
            system.request_burst(id, 0, u64::MAX),
            Err(VfxSystemError::BurstCountOverflow)
        );
        assert_eq!(system.pending_burst_count(id, 0), Some(12));
    }

    #[test]
    fn unknown_effect_and_emitter_index_are_reported() {
        let mut system = VfxSystem::new();
        let unknown = VfxInstanceId(99);
        assert_eq!(
            system.set_emitter_origin(unknown, 0, [0.0; 3]),
            Err(VfxSystemError::UnknownInstance { id: unknown })
        );
        let id = system.spawn_effect(&definition(), [0.0; 3]).unwrap();
        assert_eq!(
            system.request_burst(id, 2, 1),
            Err(VfxSystemError::EmitterIndexOutOfBounds { index: 2 })
        );
    }

    #[test]
    fn remove_and_clear_release_owned_state_without_reusing_ids() {
        let mut system = VfxSystem::new();
        let first = system.spawn_effect(&definition(), [0.0; 3]).unwrap();
        assert!(system.remove_effect(first));
        assert!(!system.remove_effect(first));
        let second = system.spawn_effect(&definition(), [0.0; 3]).unwrap();
        system.clear();
        let third = system.spawn_effect(&definition(), [0.0; 3]).unwrap();
        assert_eq!((first.get(), second.get(), third.get()), (1, 2, 3));
        assert_eq!(system.active_effect_count(), 1);
    }
}
