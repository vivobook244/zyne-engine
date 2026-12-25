//! Effect ownership, deterministic particle spawning, and explicit lifecycle operations.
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

/// Errors produced by effect-instance and spawning operations.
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
    /// A simulation delta must be finite and greater than zero.
    InvalidDelta,
    /// Integration produced a non-finite particle value; the step was rolled back.
    InvalidParticleState {
        emitter_index: usize,
        particle_id: u64,
    },
    /// A rate or combined spawn request cannot be represented by u64.
    SpawnCountOverflow { emitter_index: usize },
    /// The emitter cannot allocate another unique particle identity.
    ParticleIdExhausted { emitter_index: usize },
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
            Self::InvalidDelta => f.write_str("VFX simulation delta must be finite and positive"),
            Self::InvalidParticleState {
                emitter_index,
                particle_id,
            } => write!(
                f,
                "VFX integration produced a non-finite value for emitter {emitter_index}, particle {particle_id}"
            ),
            Self::SpawnCountOverflow { emitter_index } => write!(
                f,
                "VFX spawn request count overflowed for emitter {emitter_index}"
            ),
            Self::ParticleIdExhausted { emitter_index } => write!(
                f,
                "VFX particle identity space exhausted for emitter {emitter_index}"
            ),
        }
    }
}
impl std::error::Error for VfxSystemError {}

/// Immutable renderer-neutral state for one live particle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VfxParticleSnapshot {
    /// Owning effect instance.
    pub instance_id: VfxInstanceId,
    /// Emitter index in authored effect order.
    pub emitter_index: usize,
    /// Monotonic particle identity within its emitter instance.
    pub particle_id: u64,
    /// Current world-space position.
    pub position: [f32; 3],
    /// Current velocity in world units per second.
    pub velocity: [f32; 3],
    /// Current age in seconds.
    pub age_seconds: f32,
    /// Configured lifetime in seconds.
    pub lifetime_seconds: f32,
    /// Age divided by lifetime, clamped to [0, 1].
    pub normalized_age: f32,
    /// Current interpolated linear RGBA color.
    pub color: [f32; 4],
    /// Current interpolated world-space size.
    pub size: f32,
}

/// Per-emitter result of one spawning step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VfxEmitterSpawnReport {
    /// Effect instance that owns the emitter.
    pub instance_id: VfxInstanceId,
    /// Emitter index in authored effect order.
    pub emitter_index: usize,
    /// Burst plus rate requests observed during this step.
    pub requested: u64,
    /// Particles admitted within the emitter capacity.
    pub spawned: u64,
    /// Newest requests discarded because the emitter was at capacity.
    pub capacity_dropped: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct Particle {
    id: u64,
    position: [f32; 3],
    velocity: [f32; 3],
    lifetime: f32,
    age: f32,
}
#[derive(Debug, Clone, PartialEq)]
struct EmitterInstance {
    config: ParticleEmitterConfig,
    origin: [f32; 3],
    pending_burst_count: u64,
    rate_accumulator: f64,
    rng_state: u64,
    next_particle_id: u64,
    particles: Vec<Particle>,
}
#[derive(Debug, Clone, PartialEq)]
struct EffectInstance {
    id: VfxInstanceId,
    emitters: Vec<EmitterInstance>,
}

/// Owns active effects in insertion order. Each step integrates and expires
/// existing particles before admitting bursts and rate-based spawns.
#[derive(Debug, Clone)]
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

    /// Spawns a validated definition using seed zero.
    ///
    /// # Errors
    /// Returns an error when the origin is non-finite or an instance ID cannot be allocated.
    pub fn spawn_effect(
        &mut self,
        definition: &VfxEffectDefinition,
        origin: [f32; 3],
    ) -> Result<VfxInstanceId, VfxSystemError> {
        self.spawn_effect_with_seed(definition, origin, 0)
    }

    /// Spawns a validated definition with an explicit seed. Each emitter's
    /// stream is derived from the effect seed and authored emitter index.
    ///
    /// # Errors
    /// Returns an error when the origin is non-finite or an instance ID cannot be allocated.
    pub fn spawn_effect_with_seed(
        &mut self,
        definition: &VfxEffectDefinition,
        origin: [f32; 3],
        seed: u64,
    ) -> Result<VfxInstanceId, VfxSystemError> {
        validate_origin(origin)?;
        let next_id = self
            .next_instance_id
            .checked_add(1)
            .ok_or(VfxSystemError::InstanceIdExhausted)?;
        let emitters = definition
            .emitters()
            .iter()
            .copied()
            .enumerate()
            .map(|(index, config)| EmitterInstance {
                config,
                origin,
                pending_burst_count: 0,
                rate_accumulator: 0.0,
                rng_state: derive_emitter_seed(seed, index),
                next_particle_id: 1,
                particles: Vec::new(),
            })
            .collect();
        let id = VfxInstanceId(self.next_instance_id);
        self.instances.push(EffectInstance { id, emitters });
        self.next_instance_id = next_id;
        Ok(id)
    }

    /// Updates one emitter origin without changing other emitters.
    ///
    /// # Errors
    /// Returns an error for a non-finite origin, unknown effect, or invalid emitter index.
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

    /// Queues particles for the next spawning step.
    ///
    /// # Errors
    /// Returns an error for an unknown effect, invalid emitter index, or request-count overflow.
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

    /// Advances existing particles, expires completed particles, then spawns new ones.
    /// Uses semi-implicit Euler: velocity, position, then age. Expired particles
    /// are removed before capacity is calculated. The operation is transactional.
    ///
    /// # Errors
    /// Returns an error for an invalid delta, non-finite integration result,
    /// spawn-count overflow, or exhausted particle IDs.
    pub fn step(
        &mut self,
        delta_seconds: f32,
    ) -> Result<Vec<VfxEmitterSpawnReport>, VfxSystemError> {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return Err(VfxSystemError::InvalidDelta);
        }
        let mut candidate = self.clone();
        candidate.integrate_existing(delta_seconds)?;
        let reports = candidate.step_spawning(delta_seconds)?;
        *self = candidate;
        Ok(reports)
    }

    /// Advances rate accumulators and admits burst requests before rate requests.
    /// Newest excess requests are dropped. A burst is consumed even if dropped.
    /// This lower-level operation only spawns; use [`Self::step`] for simulation.
    ///
    /// All emitter plans are validated before any state is mutated.
    ///
    /// # Errors
    /// Returns an error for an invalid delta, spawn-count overflow, or exhausted particle IDs.
    pub fn step_spawning(
        &mut self,
        delta_seconds: f32,
    ) -> Result<Vec<VfxEmitterSpawnReport>, VfxSystemError> {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return Err(VfxSystemError::InvalidDelta);
        }
        let mut plans = Vec::new();
        for instance in &self.instances {
            for (emitter_index, emitter) in instance.emitters.iter().enumerate() {
                let rate_total = emitter.rate_accumulator
                    + f64::from(emitter.config.settings().spawn_rate) * f64::from(delta_seconds);
                if !rate_total.is_finite() || rate_total.floor() >= 18_446_744_073_709_551_616.0 {
                    return Err(VfxSystemError::SpawnCountOverflow { emitter_index });
                }
                let rate_requests = whole_spawn_requests(rate_total);
                let next_accumulator = rate_total.fract();
                let requested = emitter
                    .pending_burst_count
                    .checked_add(rate_requests)
                    .ok_or(VfxSystemError::SpawnCountOverflow { emitter_index })?;
                let available = emitter
                    .config
                    .settings()
                    .max_particles
                    .saturating_sub(emitter.particles.len());
                let spawned = requested.min(u64::try_from(available).unwrap_or(u64::MAX));
                let next_particle_id = emitter
                    .next_particle_id
                    .checked_add(spawned)
                    .ok_or(VfxSystemError::ParticleIdExhausted { emitter_index })?;
                plans.push(SpawnPlan {
                    instance_id: instance.id,
                    emitter_index,
                    next_accumulator,
                    requested,
                    spawned,
                    next_particle_id,
                });
            }
        }

        let mut reports = Vec::with_capacity(plans.len());
        for plan in plans {
            let Some(emitter) = self
                .find_instance_mut(plan.instance_id)
                .and_then(|instance| instance.emitters.get_mut(plan.emitter_index))
            else {
                return Err(VfxSystemError::UnknownInstance {
                    id: plan.instance_id,
                });
            };
            for offset in 0..plan.spawned {
                let particle = create_particle(emitter, emitter.next_particle_id + offset);
                emitter.particles.push(particle);
            }
            emitter.next_particle_id = plan.next_particle_id;
            emitter.rate_accumulator = plan.next_accumulator;
            emitter.pending_burst_count = 0;
            reports.push(VfxEmitterSpawnReport {
                instance_id: plan.instance_id,
                emitter_index: plan.emitter_index,
                requested: plan.requested,
                spawned: plan.spawned,
                capacity_dropped: plan.requested - plan.spawned,
            });
        }
        Ok(reports)
    }

    /// Removes an effect and all state it owns. Returns false if absent.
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
    /// Returns a stable immutable snapshot in effect, emitter, and spawn order.
    #[must_use]
    pub fn snapshots(&self) -> Vec<VfxParticleSnapshot> {
        let mut result = Vec::new();
        for instance in &self.instances {
            for (emitter_index, emitter) in instance.emitters.iter().enumerate() {
                let settings = emitter.config.settings();
                for particle in &emitter.particles {
                    let normalized_age = (particle.age / particle.lifetime).clamp(0.0, 1.0);
                    let color = std::array::from_fn(|channel| {
                        interpolate(
                            settings.start_color[channel],
                            settings.end_color[channel],
                            normalized_age,
                        )
                    });
                    let size = interpolate(settings.start_size, settings.end_size, normalized_age);
                    result.push(VfxParticleSnapshot {
                        instance_id: instance.id,
                        emitter_index,
                        particle_id: particle.id,
                        position: particle.position,
                        velocity: particle.velocity,
                        age_seconds: particle.age,
                        lifetime_seconds: particle.lifetime,
                        normalized_age,
                        color,
                        size,
                    });
                }
            }
        }
        result
    }

    /// Returns the number of live particles owned by an emitter.
    #[must_use]
    pub fn particle_count(&self, id: VfxInstanceId, index: usize) -> Option<usize> {
        self.instances
            .iter()
            .find(|instance| instance.id == id)
            .and_then(|instance| instance.emitters.get(index))
            .map(|emitter| emitter.particles.len())
    }
    fn integrate_existing(&mut self, delta_seconds: f32) -> Result<(), VfxSystemError> {
        for instance in &mut self.instances {
            for (emitter_index, emitter) in instance.emitters.iter_mut().enumerate() {
                let acceleration = emitter.config.settings().acceleration;
                for particle in &mut emitter.particles {
                    let mut velocity = particle.velocity;
                    let mut position = particle.position;
                    for axis in 0..3 {
                        velocity[axis] += acceleration[axis] * delta_seconds;
                        position[axis] += velocity[axis] * delta_seconds;
                    }
                    let age = particle.age + delta_seconds;
                    if !velocity.iter().all(|value| value.is_finite())
                        || !position.iter().all(|value| value.is_finite())
                        || !age.is_finite()
                    {
                        return Err(VfxSystemError::InvalidParticleState {
                            emitter_index,
                            particle_id: particle.id,
                        });
                    }
                    particle.velocity = velocity;
                    particle.position = position;
                    particle.age = age;
                }
                emitter
                    .particles
                    .retain(|particle| particle.age < particle.lifetime);
            }
        }
        Ok(())
    }

    fn find_instance_mut(&mut self, id: VfxInstanceId) -> Option<&mut EffectInstance> {
        self.instances.iter_mut().find(|instance| instance.id == id)
    }
}

#[derive(Debug, Clone, Copy)]
struct SpawnPlan {
    instance_id: VfxInstanceId,
    emitter_index: usize,
    next_accumulator: f64,
    requested: u64,
    spawned: u64,
    next_particle_id: u64,
}

// The checked upper bound in `step_spawning` guarantees this value is below 2^64.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole_spawn_requests(value: f64) -> u64 {
    value.floor() as u64
}

fn create_particle(emitter: &mut EmitterInstance, id: u64) -> Particle {
    let settings = emitter.config.settings();
    let lifetime = sample_range(
        &mut emitter.rng_state,
        settings.lifetime_min,
        settings.lifetime_max,
    );
    let mut velocity = [0.0; 3];
    for (axis, component) in velocity.iter_mut().enumerate() {
        *component = sample_range(
            &mut emitter.rng_state,
            settings.initial_velocity_min[axis],
            settings.initial_velocity_max[axis],
        );
    }
    let particle = Particle {
        id,
        position: emitter.origin,
        velocity,
        lifetime,
        age: 0.0,
    };
    debug_assert!(particle.position.iter().all(|value| value.is_finite()));
    debug_assert!(particle.velocity.iter().all(|value| value.is_finite()));
    debug_assert!(particle.lifetime.is_finite() && particle.lifetime > 0.0);
    particle
}
// Convex interpolation of finite f32 endpoints remains in their representable range.
#[allow(clippy::cast_possible_truncation)]
fn sample_range(state: &mut u64, minimum: f32, maximum: f32) -> f32 {
    let unit = f64::from(next_random_unit(state));
    (f64::from(minimum) + (f64::from(maximum) - f64::from(minimum)) * unit) as f32
}
fn next_random_unit(state: &mut u64) -> f32 {
    // xorshift64*: deterministic and independent for each emitter.
    let mut value = *state;
    value ^= value >> 12;
    value ^= value << 25;
    value ^= value >> 27;
    *state = value;
    let output = value.wrapping_mul(0x2545_F491_4F6C_DD1D);
    f32::from_bits(0x3F80_0000 | ((output >> 41) as u32)) - 1.0
}
fn derive_emitter_seed(effect_seed: u64, emitter_index: usize) -> u64 {
    let mut value = effect_seed
        .wrapping_add((emitter_index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(0xD1B5_4A32_D192_ED03);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^= value >> 31;
    if value == 0 {
        0xA076_1D64_78BD_642F
    } else {
        value
    }
}
// Convex interpolation of finite f32 endpoints stays within the f32 range.
#[allow(clippy::cast_possible_truncation)]
fn interpolate(start: f32, end: f32, amount: f32) -> f32 {
    let amount = f64::from(amount);
    (f64::from(start) + (f64::from(end) - f64::from(start)) * amount) as f32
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
    fn seeded_definition() -> VfxEffectDefinition {
        let config = ParticleEmitterConfig::new(ParticleEmitterSettings {
            spawn_rate: 0.0,
            lifetime_min: 0.5,
            lifetime_max: 2.0,
            initial_velocity_min: [-2.0; 3],
            initial_velocity_max: [2.0; 3],
            ..ParticleEmitterSettings::default()
        })
        .unwrap();
        VfxEffectDefinition::new(vec![config]).unwrap()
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
    #[test]
    fn seeded_spawning_is_reproducible_for_identical_inputs() {
        let mut a = VfxSystem::new();
        let mut b = VfxSystem::new();
        let a_id = a
            .spawn_effect_with_seed(&seeded_definition(), [1.0, 2.0, 3.0], 42)
            .unwrap();
        let b_id = b
            .spawn_effect_with_seed(&seeded_definition(), [1.0, 2.0, 3.0], 42)
            .unwrap();
        a.request_burst(a_id, 0, 8).unwrap();
        b.request_burst(b_id, 0, 8).unwrap();
        assert_eq!(a.step_spawning(0.1), b.step_spawning(0.1));
        assert_eq!(
            a.instances[0].emitters[0].particles,
            b.instances[0].emitters[0].particles
        );
    }
    #[test]
    fn emitter_random_streams_are_independent_of_other_emitters() {
        let config = seeded_definition().emitters()[0];
        let one = VfxEffectDefinition::new(vec![config]).unwrap();
        let two = VfxEffectDefinition::new(vec![config, config]).unwrap();
        let mut a = VfxSystem::new();
        let mut b = VfxSystem::new();
        let a_id = a.spawn_effect_with_seed(&one, [0.0; 3], 9).unwrap();
        let b_id = b.spawn_effect_with_seed(&two, [0.0; 3], 9).unwrap();
        a.request_burst(a_id, 0, 4).unwrap();
        b.request_burst(b_id, 0, 4).unwrap();
        a.step_spawning(0.1).unwrap();
        b.step_spawning(0.1).unwrap();
        assert_eq!(
            a.instances[0].emitters[0].particles,
            b.instances[0].emitters[0].particles
        );
    }
    #[test]
    fn bursts_are_admitted_before_rate_requests() {
        let config = ParticleEmitterConfig::new(ParticleEmitterSettings {
            spawn_rate: 10.0,
            max_particles: 3,
            ..ParticleEmitterSettings::default()
        })
        .unwrap();
        let effect = VfxEffectDefinition::new(vec![config]).unwrap();
        let mut system = VfxSystem::new();
        let id = system.spawn_effect(&effect, [0.0; 3]).unwrap();
        system.request_burst(id, 0, 2).unwrap();
        let report = system.step_spawning(0.2).unwrap()[0];
        assert_eq!(
            (report.requested, report.spawned, report.capacity_dropped),
            (4, 3, 1)
        );
        assert_eq!(system.particle_count(id, 0), Some(3));
    }
    #[test]
    fn fractional_rate_accumulator_preserves_remainder() {
        let config = ParticleEmitterConfig::new(ParticleEmitterSettings {
            spawn_rate: 2.0,
            ..ParticleEmitterSettings::default()
        })
        .unwrap();
        let effect = VfxEffectDefinition::new(vec![config]).unwrap();
        let mut system = VfxSystem::new();
        let id = system.spawn_effect(&effect, [0.0; 3]).unwrap();
        assert_eq!(system.step_spawning(0.25).unwrap()[0].spawned, 0);
        assert_eq!(system.step_spawning(0.25).unwrap()[0].spawned, 1);
        assert_eq!(system.particle_count(id, 0), Some(1));
    }
    #[test]
    fn capacity_drops_excess_requests_and_retains_existing_particles() {
        let config = ParticleEmitterConfig::new(ParticleEmitterSettings {
            spawn_rate: 0.0,
            max_particles: 2,
            ..ParticleEmitterSettings::default()
        })
        .unwrap();
        let effect = VfxEffectDefinition::new(vec![config]).unwrap();
        let mut system = VfxSystem::new();
        let id = system.spawn_effect(&effect, [0.0; 3]).unwrap();
        system.request_burst(id, 0, 5).unwrap();
        let first = system.step_spawning(0.1).unwrap()[0];
        assert_eq!(
            (first.requested, first.spawned, first.capacity_dropped),
            (5, 2, 3)
        );
        system.request_burst(id, 0, 1).unwrap();
        let second = system.step_spawning(0.1).unwrap()[0];
        assert_eq!(
            (second.requested, second.spawned, second.capacity_dropped),
            (1, 0, 1)
        );
        assert_eq!(system.particle_count(id, 0), Some(2));
    }
    #[test]
    fn spawned_particle_ids_are_monotonic() {
        let config = ParticleEmitterConfig::new(ParticleEmitterSettings {
            spawn_rate: 0.0,
            ..ParticleEmitterSettings::default()
        })
        .unwrap();
        let effect = VfxEffectDefinition::new(vec![config]).unwrap();
        let mut system = VfxSystem::new();
        let id = system.spawn_effect(&effect, [0.0; 3]).unwrap();
        system.request_burst(id, 0, 2).unwrap();
        system.step_spawning(0.1).unwrap();
        let ids = system.instances[0].emitters[0]
            .particles
            .iter()
            .map(|particle| particle.id)
            .collect::<Vec<_>>();
        assert_eq!(ids, vec![1, 2]);
    }
    #[test]
    fn step_integrates_with_semi_implicit_euler_and_exposes_snapshot() {
        let config = ParticleEmitterConfig::new(ParticleEmitterSettings {
            spawn_rate: 0.0,
            lifetime_min: 2.0,
            lifetime_max: 2.0,
            initial_velocity_min: [1.0, 0.0, 0.0],
            initial_velocity_max: [1.0, 0.0, 0.0],
            acceleration: [2.0, 0.0, 0.0],
            start_color: [1.0, 0.0, 0.0, 1.0],
            end_color: [0.0, 0.0, 1.0, 0.0],
            start_size: 2.0,
            end_size: 0.0,
            ..ParticleEmitterSettings::default()
        })
        .unwrap();
        let effect = VfxEffectDefinition::new(vec![config]).unwrap();
        let mut system = VfxSystem::new();
        let id = system.spawn_effect(&effect, [0.0; 3]).unwrap();
        system.request_burst(id, 0, 1).unwrap();
        system.step(0.5).unwrap();
        assert_eq!(system.snapshots()[0].age_seconds, 0.0);
        system.step(0.5).unwrap();
        let particle = system.snapshots()[0];
        assert_eq!(particle.velocity, [2.0, 0.0, 0.0]);
        assert_eq!(particle.position, [1.0, 0.0, 0.0]);
        assert_eq!(particle.age_seconds, 0.5);
        assert_eq!(particle.normalized_age, 0.25);
        assert_eq!(particle.color, [0.75, 0.0, 0.25, 0.75]);
        assert_eq!(particle.size, 1.5);
    }

    #[test]
    fn step_expires_at_lifetime_and_reuses_capacity() {
        let config = ParticleEmitterConfig::new(ParticleEmitterSettings {
            spawn_rate: 0.0,
            lifetime_min: 0.5,
            lifetime_max: 0.5,
            max_particles: 1,
            ..ParticleEmitterSettings::default()
        })
        .unwrap();
        let effect = VfxEffectDefinition::new(vec![config]).unwrap();
        let mut system = VfxSystem::new();
        let id = system.spawn_effect(&effect, [0.0; 3]).unwrap();
        system.request_burst(id, 0, 1).unwrap();
        system.step(0.1).unwrap();
        system.request_burst(id, 0, 1).unwrap();
        let report = system.step(0.4).unwrap()[0];
        assert_eq!((report.spawned, report.capacity_dropped), (1, 0));
        let particles = system.snapshots();
        assert_eq!(particles.len(), 1);
        assert_eq!(particles[0].particle_id, 2);
        assert_eq!(particles[0].age_seconds, 0.0);
    }

    #[test]
    fn step_rolls_back_when_integration_overflows() {
        let config = ParticleEmitterConfig::new(ParticleEmitterSettings {
            spawn_rate: 0.0,
            initial_velocity_min: [f32::MAX; 3],
            initial_velocity_max: [f32::MAX; 3],
            acceleration: [f32::MAX; 3],
            ..ParticleEmitterSettings::default()
        })
        .unwrap();
        let effect = VfxEffectDefinition::new(vec![config]).unwrap();
        let mut system = VfxSystem::new();
        let id = system.spawn_effect(&effect, [0.0; 3]).unwrap();
        system.request_burst(id, 0, 1).unwrap();
        system.step(0.1).unwrap();
        let before = system.snapshots();
        assert_eq!(
            system.step(f32::MAX),
            Err(VfxSystemError::InvalidParticleState {
                emitter_index: 0,
                particle_id: 1
            })
        );
        assert_eq!(system.snapshots(), before);
    }

    #[test]
    fn snapshots_preserve_effect_emitter_and_particle_order() {
        let config = ParticleEmitterConfig::new(ParticleEmitterSettings {
            spawn_rate: 0.0,
            ..ParticleEmitterSettings::default()
        })
        .unwrap();
        let effect = VfxEffectDefinition::new(vec![config, config]).unwrap();
        let mut system = VfxSystem::new();
        let first = system.spawn_effect(&effect, [0.0; 3]).unwrap();
        let second = system.spawn_effect(&effect, [1.0; 3]).unwrap();
        for id in [first, second] {
            system.request_burst(id, 0, 2).unwrap();
            system.request_burst(id, 1, 1).unwrap();
            system.step(0.1).unwrap();
        }
        let keys = system
            .snapshots()
            .iter()
            .map(|item| (item.instance_id.get(), item.emitter_index, item.particle_id))
            .collect::<Vec<_>>();
        assert_eq!(
            keys,
            vec![
                (1, 0, 1),
                (1, 0, 2),
                (1, 1, 1),
                (2, 0, 1),
                (2, 0, 2),
                (2, 1, 1)
            ]
        );
    }

    #[test]
    fn invalid_delta_does_not_consume_bursts_or_change_particles() {
        let mut system = VfxSystem::new();
        let id = system.spawn_effect(&definition(), [0.0; 3]).unwrap();
        system.request_burst(id, 0, 3).unwrap();
        for delta in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                system.step_spawning(delta),
                Err(VfxSystemError::InvalidDelta)
            );
            assert_eq!(system.pending_burst_count(id, 0), Some(3));
            assert_eq!(system.particle_count(id, 0), Some(0));
        }
    }
    #[test]
    fn all_emitters_are_planned_before_state_mutation() {
        let normal = ParticleEmitterConfig::new(ParticleEmitterSettings {
            spawn_rate: 0.0,
            ..ParticleEmitterSettings::default()
        })
        .unwrap();
        let huge = ParticleEmitterConfig::new(ParticleEmitterSettings {
            spawn_rate: f32::MAX,
            ..ParticleEmitterSettings::default()
        })
        .unwrap();
        let effect = VfxEffectDefinition::new(vec![normal, huge]).unwrap();
        let mut system = VfxSystem::new();
        let id = system.spawn_effect(&effect, [0.0; 3]).unwrap();
        system.request_burst(id, 0, 1).unwrap();
        assert_eq!(
            system.step_spawning(f32::MAX),
            Err(VfxSystemError::SpawnCountOverflow { emitter_index: 1 })
        );
        assert_eq!(system.pending_burst_count(id, 0), Some(1));
        assert_eq!(system.particle_count(id, 0), Some(0));
    }
}
