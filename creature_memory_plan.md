# Creature Memory System Plan

## Overview
Creatures need to remember important entities (food sources, potential mates, predators) to make intelligent decisions. Memory should decay over time, have priority levels, and integrate with the existing sensor/AI systems.

## Core Data Structures

### Memory Component
```rust
#[derive(Component, Debug, Clone)]
pub struct CreatureMemory {
    /// Food sources remembered by this creature
    pub food_memories: Vec<MemoryEntry>,
    /// Potential mates remembered by this creature
    pub mate_memories: Vec<MemoryEntry>,
    /// Predators/threats remembered by this creature
    pub threat_memories: Vec<MemoryEntry>,
    /// Maximum number of memories per category
    pub max_memories_per_category: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct MemoryEntry {
    /// Entity being remembered
    pub entity: Entity,
    /// Last known position
    pub position: Vec2,
    /// Priority (0.0 = low, 1.0 = high)
    pub priority: f32,
    /// Time since last observation (seconds)
    pub age: f32,
    /// How long this memory should persist (seconds)
    pub lifetime: f32,
    /// Type of memory
    pub memory_type: MemoryType,
}

#[derive(Debug, Clone, Copy)]
pub enum MemoryType {
    FoodPlant,
    FoodMeat,
    FoodNutrient,
    Mate,
    Predator,
}
```

## Memory Lifecycle

### Memory Formation
- Triggered by sensor system when creature detects relevant entities
- Priority based on:
  - Distance (closer = higher priority)
  - Relevance (e.g., food when hungry = higher priority)
  - Novelty (new entities get temporary boost)
- Lifetime based on memory type:
  - Food: 30-60 seconds
  - Mates: 60-120 seconds
  - Predators: 120-300 seconds (threats remembered longer)

### Memory Decay
- Age incremented each tick by `dt * sim_speed`
- Memories removed when `age > lifetime`
- Priority decay: older memories slowly lose priority
- Pruning: if category exceeds `max_memories_per_category`, remove lowest-priority

### Memory Updates
- If entity is re-observed, reset `age` to 0
- Update `position` to current location
- Boost `priority` slightly (reinforcement)

## System Integration

### New Systems

#### `memory_formation_system`
- Runs after sensor system
- Queries: `(Entity, &Position, &CreatureMemory, &SensorArray, &Energy, &DietaryLock)`
- Checks sensor outputs for detected entities
- Creates/updates memory entries based on:
  - Food detection + hunger level
  - Mate detection + energy level (reproduction ready)
  - Predator detection (always)

#### `memory_decay_system`
- Runs in FixedUpdate
- Increments age of all memory entries
- Removes expired memories
- Prunes overfull categories
- Updates memory priorities

#### `memory_query_system` (helper)
- Provides functions for AI to query memory:
  - `find_nearest_food(memory, position, dietary_lock) -> Option<Entity>`
  - `find_nearest_mate(memory, position, species_id) -> Option<Entity>`
  - `find_nearest_threat(memory, position) -> Option<Entity>`
  - `find_highest_priority(memory, type) -> Option<MemoryEntry>`

### AI Integration

#### Modify `sensor_system`
- Add memory formation triggers
- Pass detected entities to memory system

#### Modify `motor_system` / `neural_ai_system`
- Add memory queries as additional inputs
- Creatures can navigate to remembered food/mates
- Avoid remembered predators

#### Modify `forage_system`
- Check memory for known food sources before random search
- Prioritize remembered high-quality food

## Save/Load Support

### Add to `SaveData`
```rust
pub struct SaveData {
    // ... existing fields
    pub creature_memories: HashMap<Entity, CreatureMemory>,
}
```

### Serialization
- `CreatureMemory` needs `Serialize, Deserialize`
- Entity references need careful handling (use entity IDs or re-resolve on load)

## Configuration

### Constants
```rust
const MAX_MEMORIES_PER_CATEGORY: usize = 8;
const FOOD_MEMORY_LIFETIME: f32 = 45.0;  // seconds
const MATE_MEMORY_LIFETIME: f32 = 90.0;  // seconds
const THREAT_MEMORY_LIFETIME: f32 = 180.0; // seconds
const MEMORY_PRIORITY_DECAY_RATE: f32 = 0.1; // per second
```

### Genome Integration (Optional)
- Could add `memory_capacity` to phenotype (0..16 memories per category)
- Could add `memory_lifetime_multiplier` to phenotype (0.5..2.0x)

## Implementation Steps

1. **Add memory components to `components.rs`**
   - `CreatureMemory` component
   - `MemoryEntry` struct
   - `MemoryType` enum
   - Implement `Serialize, Deserialize`

2. **Create memory systems in `sim.rs`**
   - `memory_formation_system`
   - `memory_decay_system`
   - Register in app schedule

3. **Add memory query helper functions**
   - In `creature_ai.rs` or new `memory.rs` module
   - Functions for AI to query memories

4. **Integrate with sensor system**
   - Modify `sensor_system` to trigger memory formation
   - Pass relevant detections to memory

5. **Integrate with AI systems**
   - Modify `motor_system` to use memory for navigation
   - Modify `forage_system` to check memory first

6. **Add save/load support**
   - Add to `SaveData` struct
   - Serialize/deserialize in `save.rs`
   - Handle entity re-resolution on load

7. **Add tests**
   - Memory formation test
   - Memory decay test
   - Memory pruning test
   - Memory query test
   - Save/load roundtrip test
   - Integration test with foraging

## Testing Strategy

### Unit Tests
- `memory_entry_creation` - verify entry fields set correctly
- `memory_decay_removes_expired` - verify old memories removed
- `memory_pruning_keeps_highest_priority` - verify pruning logic
- `memory_query_finds_nearest` - verify query functions work

### Integration Tests
- `creature_remembers_food_source` - spawn food, creature observes, remembers
- `creature_uses_memory_to_forage` - creature navigates to remembered food
- `memory_persists_across_save_load` - save/load preserves memories
- `predator_memory_influences_avoidance` - creature avoids remembered predator

### Performance Tests
- Memory system with 1000 creatures
- Memory system with 10000 creatures
- Measure memory overhead per creature

## Estimated Effort
- Data structures: 2 hours
- Memory formation system: 4 hours
- Memory decay system: 2 hours
- Query helpers: 2 hours
- Sensor integration: 3 hours
- AI integration: 4 hours
- Save/load: 3 hours
- Tests: 4 hours
- **Total: ~24 hours**

## Future Enhancements
- Spatial clustering of memories (group nearby entities)
- Memory sharing (pheromone-based information transfer)
- Episodic memory (remember sequences of events)
- Learned associations (e.g., "red creatures are dangerous")
- Memory visualization in creature inspector
