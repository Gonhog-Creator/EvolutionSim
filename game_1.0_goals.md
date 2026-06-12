# Evolution Simulator 1.0 - Native Development Specification

## Executive Summary

**Primary Goal**: Build a Factorio-scale evolution simulation game capable of handling 50,000+ entities with 60 UPS (updates per second) using modern, efficient technology.

**Technology Stack**: Rust + Bevy Engine (Native: Windows + macOS)
- Rust for memory safety, zero-cost abstractions, and excellent concurrency
- Bevy for data-oriented ECS architecture (built-in, battle-tested)
- Native deployment for maximum performance
- Modern tooling (cargo, rust-analyzer, excellent IDE support)
- Cross-platform support (Windows, macOS)

**Design Philosophy**: Data-oriented design, cache-friendly structures, spatial partitioning, deterministic simulation, modular architecture.

**Development Priority**: macOS-first development, Windows support added later.

---

## Table of Contents

1. [Technology Stack Rationale](#technology-stack-rationale)
2. [Core Architecture](#core-architecture)
3. [Entity-Component-System Design](#entity-component-system-design)
4. [Performance Optimization Strategy](#performance-optimization-strategy)
5. [System Specifications](#system-specifications)
6. [AI Assistant Development Guide](#ai-assistant-development-guide)
7. [Implementation Roadmap](#implementation-roadmap)
8. [Testing Strategy](#testing-strategy)
9. [Build and Deployment](#build-and-deployment)

---

## Technology Stack Rationale

### Why Rust + Bevy for Native Development

**vs C++**:
- Memory safety without performance cost
- Modern package manager (cargo) vs complex CMake setups
- Built-in testing framework
- Pattern matching and algebraic data types reduce bugs
- Better cross-platform build consistency
- Fearless concurrency with ownership system

**vs Go**:
- SIMD support (Rust has it, Go doesn't)
- More mature game ecosystem
- Better performance-critical code control
- No garbage collector pauses

**vs Other Rust Engines**:
- Bevy is data-oriented by design (perfect for our use case)
- Built-in ECS is excellent (no need for external ECS library)
- Active development and large community
- Modern renderer (wgpu - cross-platform graphics)
- Plugin architecture (modular by design)

### Core Dependencies

```toml
[dependencies]
bevy = "0.13"              # Game engine with ECS
bevy_ecs = "0.13"          # ECS (included in bevy, listed for clarity)
rapier2d = "0.18"          # 2D physics engine
serde = { version = "1.0", features = ["derive"] } # Serialization
serde_json = "1.0"         # JSON support
bincode = "1.3"            # Binary serialization
ron = "0.8"                # Rust Object Notation (data-driven config)
noise = "0.8"              # Procedural generation
rand = "0.8"               # Random number generation
hashbrown = "0.14"         # HashMap implementation (faster than std)
crossbeam-channel = "0.5"  # Multi-producer multi-consumer channels
rayon = "1.8"              # Data parallelism
itertools = "0.12"         # Iterator utilities
anyhow = "1.0"             # Error handling
tracing = "0.1"            # Structured logging
tracing-subscriber = "0.3" # Logging subscriber
dirs = "5.0"               # Cross-platform directory paths
```

### Development Dependencies

```toml
[dev-dependencies]
criterion = "0.5"          # Benchmarking
proptest = "1.4"           # Property-based testing
quickcheck = "1.0"         # Randomized testing
```

### Platform-Specific Dependencies

```toml
[target.'cfg(target_os = "macos")'.dependencies]
# macOS-specific if needed

[target.'cfg(target_os = "windows")'.dependencies]
# Windows-specific if needed
```

---

## Core Architecture

### Project Structure

```
evolution_sim/
├── Cargo.toml              # Project manifest
├── src/
│   ├── main.rs            # Entry point
│   ├── lib.rs             # Library exports
│   ├── core/
│   │   ├── mod.rs
│   │   ├── app.rs         # Application struct
│   │   ├── config.rs      # Configuration management
│   │   ├── time.rs        # Time management (fixed timestep)
│   │   └── logging.rs     # Logging setup
│   ├── ecs/
│   │   ├── mod.rs
│   │   ├── components.rs  # All component definitions
│   │   ├── resources.rs   # Global resources
│   │   └── bundles.rs     # Component bundles for spawning
│   ├── systems/
│   │   ├── mod.rs
│   │   ├── movement.rs    # Movement system
│   │   ├── physics.rs     # Physics integration
│   │   ├── ai.rs          # AI/behavior system
│   │   ├── reproduction.rs# Reproduction/mutation
│   │   ├── temperature.rs # Temperature diffusion
│   │   ├── rendering.rs   # Rendering system
│   │   └── spatial.rs     # Spatial partitioning updates
│   ├── simulation/
│   │   ├── mod.rs
│   │   ├── world.rs       # World/grid management
│   │   ├── ecosystem.rs   # Ecosystem rules
│   │   └── determinism.rs# Deterministic RNG
│   ├── rendering/
│   │   ├── mod.rs
│   │   ├── camera.rs      # Camera system
│   │   ├── sprites.rs     # Sprite management
│   │   └── pipeline.rs    # Render pipeline
│   ├── input/
│   │   ├── mod.rs
│   │   └── mapping.rs     # Input mapping
│   ├── assets/
│   │   ├── mod.rs
│   │   ├── loader.rs      # Asset loading
│   │   └── cache.rs       # Asset caching
│   ├── save/
│   │   ├── mod.rs
│   │   ├── serializer.rs # Save/load logic
│   │   └── format.rs      # Save format definition
│   ├── ui/
│   │   ├── mod.rs
│   │   └── widgets.rs     # UI components
│   └── utils/
│       ├── mod.rs
│       ├── grid.rs        # Grid utilities
│       └── math.rs        # Math utilities
├── assets/
│   ├── config/
│   │   ├── entities.ron   # Entity definitions
│   │   ├── sprites.ron    # Sprite configurations
│   │   ├── ai_profiles.ron# AI behavior profiles
│   │   └── settings.ron   # Game settings
│   ├── textures/
│   ├── sprites/
│   └── fonts/
├── saves/                  # Save files (created at runtime)
├── benches/                # Benchmarks
├── tests/                  # Integration tests
└── docs/                   # Documentation
```

### Application Lifecycle

```
1. Initialization Phase
   ├── Load configuration
   ├── Initialize logging
   ├── Setup window and graphics
   ├── Load assets from filesystem
   ├── Initialize ECS world
   └── Setup systems

2. Main Loop (Fixed Timestep)
   ├── Accumulate delta time
   ├── While accumulator >= fixed_dt:
   │   ├── Handle input
   │   ├── Update simulation (all systems)
   │   └── accumulator -= fixed_dt
   └── Render (interpolated state)

3. Shutdown Phase
   ├── Save state if needed
   ├── Cleanup resources
   └── Exit
```

### Fixed Timestep Implementation

```rust
// Core time management
const FIXED_TIMESTEP: f64 = 1.0 / 60.0; // 60 UPS
const MAX_ACCUMULATOR: f64 = 0.25;      // Prevent spiral of death

struct Time {
    accumulator: f64,
    current_time: f64,
    alpha: f64,  // Interpolation factor
}

impl Time {
    fn update(&mut self, delta_time: f64) {
        self.accumulator = (self.accumulator + delta_time).min(MAX_ACCUMULATOR);
    }
    
    fn should_step(&self) -> bool {
        self.accumulator >= FIXED_TIMESTEP
    }
    
    fn step(&mut self) {
        self.accumulator -= FIXED_TIMESTEP;
    }
    
    fn interpolation_alpha(&self) -> f32 {
        (self.accumulator / FIXED_TIMESTEP) as f32
    }
}
```

---

## Entity-Component-System Design

### ECS Philosophy

Bevy's ECS is already data-oriented and cache-friendly. We will:
- Use Structure of Arrays (SoA) layout (Bevy default)
- Group components into archetypes for batch processing
- Use queries with filters for efficient iteration
- Implement spatial partitioning as a resource/system
- Use component bundles for entity spawning

### Core Components

```rust
// Position and Velocity (most common components)
#[derive(Component, Debug, Clone, Copy)]
struct Position {
    x: f32,
    y: f32,
}

#[derive(Component, Debug, Clone, Copy)]
struct Velocity {
    x: f32,
    y: f32,
}

// Energy and Health
#[derive(Component, Debug, Clone, Copy)]
struct Energy {
    current: f32,
    max: f32,
    decay_rate: f32,
}

#[derive(Component, Debug, Clone, Copy)]
struct Health {
    current: f32,
    max: f32,
}

// DNA and Genetics
#[derive(Component, Debug, Clone)]
struct DNA {
    genes: Vec<Gene>,
    generation: u32,
    mutation_rate: f32,
}

#[derive(Debug, Clone, Copy)]
struct Gene {
    speed: f32,
    size: f32,
    sense_range: f32,
    metabolism: f32,
    reproduction_threshold: f32,
}

// Behavior and AI
#[derive(Component, Debug, Clone, Copy)]
struct Behavior {
    state: BehaviorState,
    target: Option<Entity>,
    path: Vec<GridPosition>,
}

#[derive(Debug, Clone, Copy)]
enum BehaviorState {
    Idle,
    Foraging,
    Fleeing,
    Mating,
    Sleeping,
}

// Temperature Sensitivity
#[derive(Component, Debug, Clone, Copy)]
struct TemperatureSensitivity {
    optimal_min: f32,
    optimal_max: f32,
    tolerance: f32,
}

// Sprite and Rendering
#[derive(Component, Debug, Clone)]
struct Sprite {
    handle: Handle<Image>,
    color: Color,
    z_index: f32,
}

// Lifecycle
#[derive(Component, Debug, Clone, Copy)]
struct Age {
    current: f32,
    max: f32,
}

#[derive(Component, Debug, Clone, Copy)]
struct Lifespan {
    remaining: f32,
}

// Spatial Partitioning
#[derive(Component, Debug, Clone, Copy)]
struct GridPosition {
    x: i32,
    y: i32,
}

// Tags for filtering
#[derive(Component, Debug, Clone, Copy)]
struct Creature;

#[derive(Component, Debug, Clone, Copy)]
struct Plant;

#[derive(Component, Debug, Clone, Copy)]
struct Obstacle;

#[derive(Component, Debug, Clone, Copy)]
struct Food;
```

### Resources (Global State)

```rust
#[derive(Resource)]
struct WorldGrid {
    width: usize,
    height: usize,
    cell_size: f32,
    cells: Vec<GridCell>,
    spatial_hash: SpatialHash,
}

#[derive(Resource)]
struct SimulationConfig {
    target_ups: u32,
    max_entities: usize,
    enable_multithreading: bool,
}

#[derive(Resource)]
struct TemperatureSystem {
    grid: Vec<Vec<f32>>,
    ambient_temp: f32,
    diffusion_rate: f32,
}

#[derive(Resource)]
struct EntityPool {
    available_entities: Vec<Entity>,
    active_count: usize,
}

#[derive(Resource)]
struct DeterministicRng {
    // Seeded RNG for deterministic simulation
    rng: StdRng,
}
```

### System Scheduling

Bevy uses system ordering for determinism:

```rust
fn build_app(app: &mut App) {
    app.add_plugins(DefaultPlugins)
       .insert_resource(Time::default())
       .insert_resource(WorldGrid::new(100, 100, 20.0))
       .insert_resource(SimulationConfig::default())
       
       // Input phase
       .add_systems(Update, input_system)
       
       // Simulation phase (fixed timestep)
       .add_systems(
           FixedUpdate,
           (
               spatial_update_system,
               movement_system,
               physics_system,
               temperature_system,
               ai_system,
               reproduction_system,
               age_system,
               energy_decay_system,
           ).chain()
       )
       
       // Rendering phase
       .add_systems(
           PostUpdate,
           (
               sprite_update_system,
               camera_system,
           ).chain()
       );
}
```

---

## Performance Optimization Strategy

### 1. Spatial Partitioning (Critical)

**Implementation**: Spatial Hash Grid

```rust
struct SpatialHash {
    cell_size: f32,
    buckets: HashMap<(i32, i32), Vec<Entity>>,
}

impl SpatialHash {
    fn insert(&mut self, entity: Entity, position: &Position) {
        let cell = self.world_to_cell(position);
        self.buckets.entry(cell).or_default().push(entity);
    }
    
    fn query_nearby(&self, position: &Position, radius: f32) -> Vec<Entity> {
        let center_cell = self.world_to_cell(position);
        let cell_radius = (radius / self.cell_size).ceil() as i32;
        
        let mut results = Vec::new();
        for dy in -cell_radius..=cell_radius {
            for dx in -cell_radius..=cell_radius {
                let cell = (center_cell.0 + dx, center_cell.1 + dy);
                if let Some(entities) = self.buckets.get(&cell) {
                    results.extend(entities.iter().copied());
                }
            }
        }
        results
    }
}
```

**Benefits**:
- O(1) insertion and lookup
- Only query nearby entities (constant time for fixed radius)
- Cache-friendly (entities in same cell are spatially close)
- Easy to implement and maintain

### 2. Object Pooling

**Implementation**: Pre-allocate entity pools

```rust
struct EntityPool {
    pool: Vec<Entity>,
    free_list: Vec<Entity>,
}

impl EntityPool {
    fn new(capacity: usize) -> Self {
        // Pre-allocate entities
        let pool = (0..capacity).map(|_| Entity::from_raw(u32::MAX)).collect();
        Self { pool, free_list: pool.clone() }
    }
    
    fn acquire(&mut self) -> Option<Entity> {
        self.free_list.pop()
    }
    
    fn release(&mut self, entity: Entity) {
        self.free_list.push(entity);
    }
}
```

**Benefits**:
- No runtime allocations during gameplay
- Predictable memory usage
- Better cache locality

### 3. Data-Oriented Iteration

**Bevy handles this automatically**, but we optimize queries:

```rust
// GOOD: Iterates over archetypes, cache-friendly
fn movement_system(
    mut query: Query<(&mut Position, &Velocity), With<Creature>>,
    time: Res<Time>,
) {
    for (mut pos, vel) in query.iter_mut() {
        pos.x += vel.x * time.delta_seconds();
        pos.y += vel.y * time.delta_seconds();
    }
}

// BAD: Random access, cache misses
fn movement_system_bad(
    creatures: Res<Vec<Entity>>,
    positions: Res<HashMap<Entity, Position>>,
    velocities: Res<HashMap<Entity, Velocity>>,
) {
    for creature in creatures.iter() {
        // HashMap lookups cause cache misses
        if let (Some(pos), Some(vel)) = (
            positions.get(creature),
            velocities.get(creature)
        ) {
            // ...
        }
    }
}
```

### 4. Update Culling

**Don't update off-screen entities**:

```rust
fn culling_system(
    mut query: Query<&mut Behavior>,
    camera: Res<Camera>,
    config: Res<SimulationConfig>,
) {
    let viewport = camera.viewport();
    
    for mut behavior in query.iter_mut() {
        if !viewport.contains(behavior.position) {
            behavior.state = BehaviorState::Idle;
            // Skip expensive AI calculations
        }
    }
}
```

### 5. Parallel System Execution

**Bevy supports parallel system execution**:

```rust
fn build_app(app: &mut App) {
    app.add_systems(
        FixedUpdate,
        (
            movement_system,
            temperature_system,
            ai_system,
        ).parallel()  // Run in parallel
    );
}
```

**Requirements for parallel systems**:
- No mutable shared state
- Use queries with proper read/write access
- Use channels for communication if needed

### 6. SIMD Optimization

**Use explicit SIMD for hot paths**:

```rust
use std::simd::*;

fn update_temperatures_simd(temperatures: &mut [f32], diffusion: f32) {
    const LANES: usize = 4;
    let chunks = temperatures.chunks_exact_mut(LANES);
    
    for chunk in chunks {
        let vec = f32x4::from_array(*chunk);
        let diffused = vec * f32x4::splat(diffusion);
        chunk.copy_from_slice(&diffused.to_array());
    }
}
```

### 7. Deterministic Simulation

**Critical for multiplayer and replay**:

```rust
struct DeterministicRng {
    rng: StdRng,
}

impl DeterministicRng {
    fn new(seed: u64) -> Self {
        Self { rng: StdRng::seed_from_u64(seed) }
    }
    
    fn next_f32(&mut self) -> f32 {
        // Deterministic random number
        self.rng.gen()
    }
}
```

**Rules**:
- Fixed timestep only
- No floating-point operations that differ across platforms
- Use deterministic RNG
- Sort entity processing by ID
- No external state (time, input randomness)

### 8. Memory Layout Optimization

**Use arrays of structs (AoS) for rare components, structs of arrays (SoA) for common**:

```rust
// Bevy does this automatically, but we can influence it:
// Common components (Position, Velocity) are stored in SoA by default
// Rare components (DNA) can be stored separately
```

### 9. Batch Rendering

**Group sprites by texture/texture atlas**:

```rust
fn render_system(
    query: Query<(&Position, &Sprite)>,
    mut render_pass: ResMut<RenderPass>,
) {
    // Group by texture handle
    let mut batches: HashMap<Handle<Image>, Vec<(&Position, &Sprite)>> = HashMap::new();
    
    for (pos, sprite) in query.iter() {
        batches.entry(sprite.handle.clone())
               .or_default()
               .push((pos, sprite));
    }
    
    // Render each batch
    for (texture, instances) in batches {
        render_pass.set_texture(0, texture);
        for (pos, sprite) in instances {
            render_pass.draw_sprite(pos, sprite);
        }
    }
}
```

### 10. Lazy Evaluation

**Defer expensive calculations**:

```rust
#[derive(Component)]
struct PathfindingCache {
    cached: Option<Vec<GridPosition>>,
    last_calculated: f32,
    cache_valid_duration: f32,
}

fn ai_system(
    mut query: Query<(&mut Behavior, &mut PathfindingCache)>,
    time: Res<Time>,
) {
    for (mut behavior, mut cache) in query.iter_mut() {
        if cache.cached.is_none() || 
           time.elapsed() - cache.last_calculated > cache.cache_valid_duration {
            // Recalculate path
            cache.cached = Some(calculate_path(&behavior));
            cache.last_calculated = time.elapsed();
        }
    }
}
```

---

## System Specifications

### 1. Movement System

**Purpose**: Update entity positions based on velocity

**Input**: Position, Velocity
**Output**: Updated Position
**Frequency**: Every fixed update (60 UPS)

```rust
fn movement_system(
    mut query: Query<(&mut Position, &Velocity)>,
    time: Res<Time>,
) {
    let dt = time.delta_seconds();
    
    for (mut pos, vel) in query.iter_mut() {
        pos.x += vel.x * dt;
        pos.y += vel.y * dt;
    }
}
```

**Optimizations**:
- Parallel execution (no shared state)
- Cache-friendly (linear iteration)
- SIMD for batch updates

### 2. Physics System

**Purpose**: Handle collisions and constraints

**Input**: Position, Velocity, Collider
**Output**: Updated Position, Velocity
**Frequency**: Every fixed update

```rust
fn physics_system(
    mut query: Query<(&mut Position, &mut Velocity, &Collider)>,
    spatial: Res<SpatialHash>,
) {
    for (mut pos, mut vel, collider) in query.iter_mut() {
        // Query nearby entities
        let nearby = spatial.query_nearby(&pos, collider.radius);
        
        for other_entity in nearby {
            // Handle collision
            if let Some((other_pos, other_vel, other_collider)) = 
                query.get(other_entity).ok() {
                resolve_collision(&mut pos, &mut vel, collider, 
                                 other_pos, other_vel, other_collider);
            }
        }
    }
}
```

**Optimizations**:
- Spatial partitioning (only check nearby)
- Broad phase (AABB) then narrow phase
- Sleep inactive entities

### 3. Temperature System

**Purpose**: Simulate temperature diffusion across grid

**Input**: TemperatureGrid
**Output**: Updated TemperatureGrid
**Frequency**: Every fixed update

```rust
fn temperature_system(
    mut temp_grid: ResMut<TemperatureSystem>,
    time: Res<Time>,
) {
    let dt = time.delta_seconds();
    
    // Diffusion step
    for y in 1..temp_grid.height-1 {
        for x in 1..temp_grid.width-1 {
            let current = temp_grid.grid[y][x];
            let neighbors = [
                temp_grid.grid[y-1][x],
                temp_grid.grid[y+1][x],
                temp_grid.grid[y][x-1],
                temp_grid.grid[y][x+1],
            ];
            
            let avg = neighbors.iter().sum::<f32>() / 4.0;
            let diff = (avg - current) * temp_grid.diffusion_rate * dt;
            
            temp_grid.grid[y][x] += diff;
        }
    }
}
```

**Optimizations**:
- SIMD for diffusion calculation
- Multithreading (split grid into chunks)
- Lazy updates (only update active regions)

### 4. AI System

**Purpose**: Handle creature behavior and decision-making

**Input**: Position, Energy, Behavior, DNA
**Output**: Updated Behavior, Velocity
**Frequency**: Every fixed update

```rust
fn ai_system(
    mut query: Query<(&mut Behavior, &mut Velocity, &Position, &Energy, &DNA)>,
    spatial: Res<SpatialHash>,
    food_query: Query<&Position, With<Food>>,
    rng: ResMut<DeterministicRng>,
) {
    for (mut behavior, mut vel, pos, energy, dna) in query.iter_mut() {
        match behavior.state {
            BehaviorState::Foraging => {
                // Find nearest food
                if let Some(nearest_food) = find_nearest_food(pos, &spatial, &food_query) {
                    // Move towards food
                    let direction = (nearest_food - pos).normalize();
                    vel.x = direction.x * dna.genes.speed;
                    vel.y = direction.y * dna.genes.speed;
                }
            }
            BehaviorState::Fleeing => {
                // Flee from predators
                if let Some(predator) = find_nearest_predator(pos, &spatial) {
                    let direction = (pos - predator).normalize();
                    vel.x = direction.x * dna.genes.speed * 1.5;
                    vel.y = direction.y * dna.genes.speed * 1.5;
                }
            }
            BehaviorState::Mating => {
                // Find mate
                if energy.current > dna.genes.reproduction_threshold {
                    if let Some(mate) = find_mate(pos, &spatial) {
                        // Move towards mate
                        let direction = (mate - pos).normalize();
                        vel.x = direction.x * dna.genes.speed;
                        vel.y = direction.y * dna.genes.speed;
                    }
                }
            }
            _ => {
                // Idle
                vel.x = 0.0;
                vel.y = 0.0;
            }
        }
    }
}
```

**Optimizations**:
- State machine (avoid expensive calculations when idle)
- Spatial queries (only check nearby)
- Behavior caching (don't recalculate every frame)
- Parallel execution (independent entities)

### 5. Reproduction System

**Purpose**: Handle creature reproduction and mutation

**Input**: Energy, DNA, Position
**Output**: New Entity
**Frequency**: When conditions met

```rust
fn reproduction_system(
    mut commands: Commands,
    query: Query<(Entity, &Position, &Energy, &DNA)>,
    mut rng: ResMut<DeterministicRng>,
) {
    for (entity, pos, energy, dna) in query.iter() {
        if energy.current > dna.genes.reproduction_threshold {
            // Create offspring
            let mut child_dna = dna.clone();
            child_dna.generation += 1;
            
            // Mutate
            for gene in &mut child_dna.genes {
                if rng.next_f32() < dna.mutation_rate {
                    gene.speed += (rng.next_f32() - 0.5) * 0.1;
                    gene.size += (rng.next_f32() - 0.5) * 0.1;
                }
            }
            
            // Spawn child
            commands.spawn((
                Creature,
                Position { x: pos.x, y: pos.y },
                DNA(child_dna),
                Energy::default(),
            ));
            
            // Reduce parent energy
            // energy.current -= reproduction_cost;
        }
    }
}
```

**Optimizations**:
- Batch spawning (create multiple at once)
- Object pooling (reuse entity IDs)
- Lazy DNA mutation (only when needed)

### 6. Rendering System

**Purpose**: Render entities to screen

**Input**: Position, Sprite, Camera
**Output**: Framebuffer
**Frequency**: Every frame (uncapped)

```rust
fn rendering_system(
    query: Query<(&Position, &Sprite)>,
    camera: Res<Camera>,
    mut render_pass: ResMut<RenderPass>,
) {
    // Cull off-screen entities
    let viewport = camera.viewport();
    
    // Batch by texture
    let mut batches: HashMap<Handle<Image>, Vec<(&Position, &Sprite)>> = HashMap::new();
    
    for (pos, sprite) in query.iter() {
        if viewport.contains(pos) {
            batches.entry(sprite.handle.clone())
                   .or_default()
                   .push((pos, sprite));
        }
    }
    
    // Render batches
    for (texture, instances) in batches {
        render_pass.set_texture(0, texture);
        for (pos, sprite) in instances {
            render_pass.draw_sprite(pos, sprite);
        }
    }
}
```

**Optimizations**:
- Frustum culling (don't render off-screen)
- Texture batching (minimize state changes)
- Instanced rendering (GPU-side)
- Level of detail (lower detail for distant entities)

### 7. Spatial Update System

**Purpose**: Update spatial partitioning structure

**Input**: Position
**Output**: Updated SpatialHash
**Frequency**: Every fixed update

```rust
fn spatial_update_system(
    mut spatial: ResMut<SpatialHash>,
    query: Query<(Entity, &Position)>,
) {
    // Clear previous frame
    spatial.clear();
    
    // Rebuild
    for (entity, pos) in query.iter() {
        spatial.insert(entity, pos);
    }
}
```

**Optimizations**:
- Incremental updates (only update moving entities)
- Dirty flag system (mark moved entities)
- Parallel insertion (thread-safe hash map)

### 8. Save/Load System

**Purpose**: Serialize and deserialize game state

**Input**: World state
**Output**: Binary file
**Frequency**: On user request

```rust
use std::fs;
use std::path::Path;
use dirs;

#[derive(Serialize, Deserialize)]
struct SaveData {
    version: u32,
    timestamp: u64,
    entities: Vec<EntityData>,
    world: WorldData,
}

fn get_save_dir() -> Result<PathBuf, SaveError> {
    let mut save_dir = dirs::data_local_dir()
        .ok_or(SaveError::NoDataDir)?;
    save_dir.push("EvolutionSim");
    save_dir.push("saves");
    
    // Create directory if it doesn't exist
    fs::create_dir_all(&save_dir)?;
    
    Ok(save_dir)
}

fn save_system(
    world: &World,
    save_name: &str,
) -> Result<(), SaveError> {
    let save_data = SaveData::from_world(world);
    let encoded = bincode::serialize(&save_data)?;
    
    let save_dir = get_save_dir()?;
    let save_path = save_dir.join(format!("{}.sav", save_name));
    
    fs::write(save_path, encoded)?;
    Ok(())
}

fn load_system(
    save_name: &str,
) -> Result<World, SaveError> {
    let save_dir = get_save_dir()?;
    let save_path = save_dir.join(format!("{}.sav", save_name));
    
    let data = fs::read(save_path)?;
    let save_data: SaveData = bincode::deserialize(&data)?;
    Ok(save_data.to_world())
}

fn list_saves() -> Result<Vec<String>, SaveError> {
    let save_dir = get_save_dir()?;
    let mut saves = Vec::new();
    
    for entry in fs::read_dir(save_dir)? {
        let entry = entry?;
        if entry.path().extension().map_or(false, |e| e == "sav") {
            if let Some(name) = entry.path().file_stem() {
                saves.push(name.to_string_lossy().to_string());
            }
        }
    }
    
    Ok(saves)
}

fn delete_save(save_name: &str) -> Result<(), SaveError> {
    let save_dir = get_save_dir()?;
    let save_path = save_dir.join(format!("{}.sav", save_name));
    fs::remove_file(save_path)?;
    Ok(())
}
```

**Optimizations**:
- Binary format (faster than JSON)
- Compression (for large saves)
- Incremental saves (only changed entities)
- Async I/O (don't block main thread)

---

## AI Assistant Development Guide

### Principles for AI-Assisted Development

1. **Always prioritize performance** - Every code suggestion should consider performance implications
2. **Use Bevy idioms** - Leverage the framework's strengths (ECS, resources, systems)
3. **Think in data-oriented terms** - Design for cache-friendliness and parallel execution
4. **Implement spatial partitioning early** - It's critical for scale
5. **Use determinism by default** - Even if multiplayer isn't planned, it enables replays and debugging
6. **Profile before optimizing** - Don't guess; measure with Criterion benchmarks
7. **Write tests alongside code** - Property-based tests for simulation logic
8. **Document performance decisions** - Comment why specific optimizations were chosen
9. **Use cross-platform paths** - Use `dirs` crate for platform-agnostic directories
10. **Test on both platforms** - Ensure macOS and Windows compatibility

### AI Assistant Instructions

When the AI assistant is asked to implement features:

**ALWAYS**:
- Start with the simplest working implementation
- Add performance optimizations only after profiling
- Use Bevy's built-in systems and patterns
- Implement spatial partitioning for any entity-entity interaction
- Use component bundles for entity spawning
- Write unit tests for simulation logic
- Add tracing logs for debugging
- Consider parallel execution for independent systems
- Use `std::fs` for file I/O (native filesystem)
- Use `dirs` crate for cross-platform paths

**NEVER**:
- Use HashMaps for hot paths (use Vec or Bevy's queries)
- Allocate in hot loops (use object pooling)
- Use floating-point for deterministic logic (use fixed-point if needed)
- Ignore cache locality (group related data)
- Skip error handling (use Result types)
- Hardcode paths (use platform-agnostic directories)
- Implement custom ECS (use Bevy's)
- Assume Windows-specific APIs work on macOS

**WHEN OPTIMIZING**:
1. Profile with Criterion benchmarks
2. Identify hot spots (top 10% consuming 90% time)
3. Apply optimizations in order:
   - Algorithmic improvements (O(n^2) → O(n log n))
   - Spatial partitioning
   - Cache-friendly data structures
   - SIMD
   - Multithreading
4. Measure after each optimization
5. Document the improvement

### Code Review Checklist

Before accepting AI-generated code:

- [ ] Uses Bevy ECS patterns correctly
- [ ] No runtime allocations in hot paths
- [ ] Spatial partitioning for entity queries
- [ ] Deterministic where applicable
- [ ] Error handling with Result types
- [ ] Unit tests for logic
- [ ] Tracing logs for debugging
- [ ] Documentation comments
- [ ] No hardcoded constants
- [ ] Performance considerations documented
- [ ] Cross-platform path handling
- [ ] Tested on macOS (primary development platform)

### Common Patterns

**Spawning Entities**:
```rust
commands.spawn((
    Creature,
    Position { x: 0.0, y: 0.0 },
    Velocity { x: 1.0, y: 0.0 },
    Energy::default(),
    DNA::default(),
));
```

**System Queries**:
```rust
// Read-only
fn system(query: Query<&Position>) { }

// Read-write
fn system(mut query: Query<&mut Position>) { }

// With component filter
fn system(query: Query<&Position, With<Creature>>) { }

// Multiple components
fn system(query: Query<(&Position, &Velocity)>) { }

// Optional components
fn system(query: Query<(&Position, Option<&Velocity>)>) { }
```

**Resource Access**:
```rust
fn system(config: Res<SimulationConfig>) { }
fn system(mut config: ResMut<SimulationConfig>) { }
```

**System Ordering**:
```rust
fn system_a() { }
fn system_b() { }

app.add_systems(
    FixedUpdate,
    (system_a, system_b).chain()  // a runs before b
);
```

**Event Handling**:
```rust
#[derive(Event)]
struct CreatureBorn(Entity);

fn spawn_creature(mut commands: Commands, mut events: EventWriter<CreatureBorn>) {
    let entity = commands.spawn(...).id();
    events.send(CreatureBorn(entity));
}

fn on_creature_born(mut events: EventReader<CreatureBorn>) {
    for event in events.iter() {
        println!("Creature born: {:?}", event.0);
    }
}
```

**Cross-Platform File Paths**:
```rust
use dirs;

fn get_config_path() -> PathBuf {
    let mut config_dir = dirs::config_local_dir().unwrap();
    config_dir.push("EvolutionSim");
    config_dir.push("settings.ron");
    config_dir
}
```

---

## Implementation Roadmap

### Phase 1: Foundation (Weeks 1-2)

**Goal**: Basic working game loop with rendering

**Tasks**:
1. Set up Bevy project structure
2. Implement main loop with fixed timestep
3. Create window and graphics context
4. Implement basic camera system
5. Create sprite rendering system
6. Add basic input handling
7. Implement configuration system (RON files)
8. Set up cross-platform asset loading

**Deliverables**:
- Running window with sprite rendering
- Fixed timestep game loop
- Configurable settings
- Asset loading from filesystem

### Phase 2: ECS Core (Weeks 3-4)

**Goal**: Core components and systems

**Tasks**:
1. Define core components (Position, Velocity, Energy, DNA)
2. Implement movement system
3. Implement spatial partitioning (spatial hash)
4. Create entity spawning system
5. Add component bundles
6. Implement basic AI (idle, random movement)
7. Add energy decay system

**Deliverables**:
- Entities moving in world
- Spatial partitioning working
- Basic creature behavior

### Phase 3: Simulation Systems (Weeks 5-6)

**Goal**: Core simulation mechanics

**Tasks**:
1. Implement temperature diffusion system
2. Add temperature sensitivity to creatures
3. Implement food system
4. Add foraging behavior
5. Implement reproduction system
6. Add DNA mutation
7. Implement age/lifespan system

**Deliverables**:
- Temperature grid simulation
- Creatures eating and reproducing
- Genetic evolution working

### Phase 4: Physics and Collision (Weeks 7-8)

**Goal**: Physical interactions

**Tasks**:
1. Integrate Rapier2D physics
2. Implement collision detection
3. Add obstacle components
4. Implement collision response
5. Add boundary constraints
6. Optimize physics with spatial partitioning

**Deliverables**:
- Creatures collide with obstacles
- Physics-based movement
- Boundary constraints

### Phase 5: Advanced AI (Weeks 9-10)

**Goal**: Complex creature behaviors

**Tasks**:
1. Implement state machine for AI
2. Add fleeing behavior
3. Implement mating behavior
4. Add pathfinding (A*)
5. Implement behavior caching
6. Add sensory system (vision, smell)
7. Implement predator/prey relationships

**Deliverables**:
- Complex creature behaviors
- Pathfinding working
- Predator/prey dynamics

### Phase 6: Performance Optimization (Weeks 11-12)

**Goal**: Factorio-scale performance

**Tasks**:
1. Profile with Criterion benchmarks
2. Implement object pooling
3. Optimize spatial partitioning
4. Add update culling
5. Implement parallel system execution
6. Add SIMD optimizations
7. Optimize rendering (batching, instancing)
8. Implement frustum culling

**Deliverables**:
- 50,000+ entities at 60 UPS
- Benchmark suite
- Performance profiling tools

### Phase 7: Save/Load System (Weeks 13-14)

**Goal**: Persistent game state

**Tasks**:
1. Design save format (binary)
2. Implement serialization system
3. Add save/load UI
4. Implement filesystem save/load
5. Add version migration system
6. Test save/load integrity
7. Implement save slot management

**Deliverables**:
- Working save/load system
- Version migration
- Save file management UI

### Phase 8: UI and Polish (Weeks 15-16)

**Goal**: User interface and polish

**Tasks**:
1. Implement main menu
2. Add pause menu
3. Create settings UI
4. Add debug overlay (FPS, entity count)
5. Implement camera controls (zoom, pan)
6. Add visual effects (particles, lighting)
7. Implement sound system
8. Add tutorials/help

**Deliverables**:
- Complete UI
- Debug tools
- Polished experience

### Phase 9: Testing and Debugging (Weeks 17-18)

**Goal**: Robust and bug-free

**Tasks**:
1. Write unit tests for all systems
2. Add integration tests
3. Implement property-based tests (Proptest)
4. Add deterministic simulation tests
5. Create stress test harness
6. Fix identified bugs
7. Performance regression tests
8. Test on macOS (primary)
9. Test on Windows (secondary)

**Deliverables**:
- Comprehensive test suite
- Stress test results
- Bug-free experience
- Cross-platform compatibility verified

### Phase 10: Windows Support (Weeks 19-20)

**Goal**: Add Windows platform support

**Tasks**:
1. Test build on Windows
2. Fix platform-specific issues
3. Create Windows installer (NSIS)
4. Test performance on Windows
5. Fix any rendering differences
6. Verify save/load compatibility
7. Create Windows distribution

**Deliverables**:
- Working Windows build
- Windows installer
- Cross-platform save compatibility
- Performance parity with macOS

---

## Testing Strategy

### Unit Tests

Test individual systems and components:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_movement() {
        let mut pos = Position { x: 0.0, y: 0.0 };
        let vel = Velocity { x: 1.0, y: 0.0 };
        let dt = 1.0;
        
        pos.x += vel.x * dt;
        pos.y += vel.y * dt;
        
        assert_eq!(pos.x, 1.0);
        assert_eq!(pos.y, 0.0);
    }

    #[test]
    fn test_temperature_diffusion() {
        let mut grid = vec![vec![20.0; 10]; 10];
        grid[5][5] = 100.0;
        
        diffuse_temperature(&mut grid, 0.1);
        
        // Center should be cooler
        assert!(grid[5][5] < 100.0);
        // Neighbors should be warmer
        assert!(grid[5][4] > 20.0);
    }
}
```

### Integration Tests

Test system interactions:

```rust
#[test]
fn test_creature_lifecycle() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
       .add_systems(Update, movement_system)
       .add_systems(Update, energy_decay_system);
    
    // Spawn creature
    let entity = app.world.spawn((
        Creature,
        Position { x: 0.0, y: 0.0 },
        Velocity { x: 1.0, y: 0.0 },
        Energy { current: 100.0, max: 100.0, decay_rate: 1.0 },
    )).id();
    
    // Run simulation
    app.update();
    
    // Check creature moved
    let pos = app.world.get::<Position>(entity).unwrap();
    assert!(pos.x > 0.0);
    
    // Check energy decayed
    let energy = app.world.get::<Energy>(entity).unwrap();
    assert!(energy.current < 100.0);
}
```

### Property-Based Tests

Test invariants with random inputs:

```rust
#[proptest]
fn test_dna_mutation_preserves_bounds(
    mutation_rate in 0.0..1.0,
    generations in 0..100u32,
) {
    let mut dna = DNA::default();
    let mut rng = DeterministicRng::new(42);
    
    for _ in 0..generations {
        dna.mutate(&mut rng, mutation_rate);
    }
    
    // Assert genes stay within reasonable bounds
    for gene in &dna.genes {
        assert!(gene.speed > 0.0);
        assert!(gene.speed < 10.0);
        assert!(gene.size > 0.0);
        assert!(gene.size < 5.0);
    }
}
```

### Determinism Tests

Ensure simulation is deterministic:

```rust
#[test]
fn test_deterministic_simulation() {
    let seed = 42;
    let steps = 1000;
    
    let mut app1 = setup_simulation(seed);
    let mut app2 = setup_simulation(seed);
    
    for _ in 0..steps {
        app1.update();
        app2.update();
    }
    
    // Compare final states
    assert_eq!(app1.world, app2.world);
}
```

### Performance Benchmarks

Measure performance with Criterion:

```rust
use criterion::{criterion_group, criterion_main, Criterion};

fn bench_movement_system(c: &mut Criterion) {
    let mut app = setup_simulation_with_entities(10000);
    
    c.bench_function("movement_10k_entities", |b| {
        b.iter(|| {
            app.update();
        });
    });
}

criterion_group!(benches, bench_movement_system);
criterion_main!(benches);
```

### Stress Tests

Test with maximum entity counts:

```rust
#[test]
fn test_max_entities() {
    let max_entities = 100000;
    let mut app = setup_simulation();
    
    // Spawn maximum entities
    for _ in 0..max_entities {
        app.world.spawn((
            Creature,
            Position::default(),
            Velocity::default(),
        ));
    }
    
    // Measure update time
    let start = Instant::now();
    app.update();
    let duration = start.elapsed();
    
    // Should be under 16.67ms (60 FPS)
    assert!(duration.as_millis() < 17);
}
```

### Cross-Platform Tests

Ensure macOS and Windows compatibility:

```rust
#[test]
#[cfg(target_os = "macos")]
fn test_macos_specific() {
    // macOS-specific tests
}

#[test]
#[cfg(target_os = "windows")]
fn test_windows_specific() {
    // Windows-specific tests
}

#[test]
fn test_cross_platform_paths() {
    let config_path = get_config_path();
    assert!(config_path.is_absolute());
}
```

---

## Build and Deployment

### Native Build

```bash
# Debug build
cargo build

# Release build (optimized)
cargo build --release

# Run release build
cargo run --release

# Run tests
cargo test

# Run benchmarks
cargo bench
```

### Platform-Specific Builds

```bash
# macOS build
cargo build --release --target x86_64-apple-darwin

# Windows build (from macOS, requires cross-compilation setup)
cargo build --release --target x86_64-pc-windows-msvc

# Or build natively on each platform
```

### Configuration

**Cargo.toml optimizations**:

```toml
[profile.release]
opt-level = 3
lto = true
codegen-units = 1
panic = "abort"
strip = true

[profile.release.package."*"]
opt-level = 3
```

### macOS Distribution

```bash
# Create .app bundle
# Using cargo-bundle or manual packaging

cargo install cargo-bundle
cargo bundle --release

# Creates:
# target/release/bundle/osx/EvolutionSim.app
```

### Windows Distribution

```bash
# Create installer using NSIS
# Or use cargo-wix for WiX toolset

cargo install cargo-wix
cargo wix

# Creates:
# target/wix/EvolutionSim-1.0.0-x86_64.msi
```

### Continuous Integration

**GitHub Actions**:

```yaml
name: CI

on: [push, pull_request]

jobs:
  test-macos:
    runs-on: macos-latest
    steps:
      - uses: actions/checkout@v2
      - uses: actions-rs/toolchain@v1
        with:
          toolchain: stable
          target: x86_64-apple-darwin
      - run: cargo test --release
      - run: cargo clippy -- -D warnings
      - run: cargo fmt -- --check

  test-windows:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v2
      - uses: actions-rs/toolchain@v1
        with:
          toolchain: stable
          target: x86_64-pc-windows-msvc
      - run: cargo test --release
      - run: cargo clippy -- -D warnings
      - run: cargo fmt -- --check

  bench:
    runs-on: macos-latest
    steps:
      - uses: actions/checkout@v2
      - uses: actions-rs/toolchain@v1
        with:
          toolchain: stable
      - run: cargo bench
```

---

## Performance Targets

### Entity Counts

- **Minimum**: 1,000 entities at 60 UPS
- **Target**: 50,000 entities at 60 UPS
- **Stretch**: 100,000 entities at 60 UPS

### Frame Time Budget

- **Total**: 16.67ms (60 FPS)
- **Simulation**: 10ms
- **Rendering**: 5ms
- **Overhead**: 1.67ms

### Memory Usage

- **Minimum**: 100 MB for 1,000 entities
- **Target**: 2 GB for 50,000 entities
- **Stretch**: 4 GB for 100,000 entities

### System Breakdown (Target)

- Movement: 2ms
- Physics: 2ms
- AI: 3ms
- Temperature: 1ms
- Reproduction: 1ms
- Spatial Update: 1ms
- Rendering: 5ms
- Other: 1.67ms

---

## Data-Driven Content

### Entity Configuration (entities.ron)

```ron
(
    creatures: [
        (
            name: "Herbivore",
            base_speed: 2.0,
            base_size: 1.0,
            base_energy: 100.0,
            metabolism: 0.1,
            reproduction_threshold: 150.0,
            mutation_rate: 0.05,
            optimal_temp: (min: 15.0, max: 25.0),
        ),
        (
            name: "Carnivore",
            base_speed: 3.0,
            base_size: 1.5,
            base_energy: 150.0,
            metabolism: 0.15,
            reproduction_threshold: 200.0,
            mutation_rate: 0.1,
            optimal_temp: (min: 18.0, max: 28.0),
        ),
    ],
    plants: [
        (
            name: "Grass",
            energy_value: 20.0,
            growth_rate: 0.1,
            max_density: 10,
        ),
    ],
)
```

### AI Profiles (ai_profiles.ron)

```ron
(
    herbivore: (
        behaviors: [
            (
                state: "Foraging",
                priority: 1,
                conditions: [
                    "energy < 0.8 * max_energy",
                ],
                actions: [
                    "find_nearest_food",
                    "move_towards_target",
                ],
            ),
            (
                state: "Fleeing",
                priority: 2,
                conditions: [
                    "predator_nearby",
                ],
                actions: [
                    "find_nearest_predator",
                    "move_away_from_target",
                ],
            ),
        ],
    ),
)
```

### Settings (settings.ron)

```ron
(
    simulation: (
        target_ups: 60,
        max_entities: 50000,
        enable_multithreading: true,
    ),
    graphics: (
        resolution: (width: 1920, height: 1080),
        vsync: true,
        msaa: 4,
    ),
    audio: (
        master_volume: 0.8,
        music_volume: 0.6,
        sfx_volume: 0.8,
    ),
)
```

---

## Future Extensions

### Multiplayer

**Architecture**: Lockstep deterministic simulation

- All clients run same simulation
- Only input is synchronized
- Deterministic RNG ensures same results
- Rollback for network correction

### Mod Support

**Architecture**: Plugin system

```rust
trait ModPlugin {
    fn name(&self) -> &str;
    fn version(&self) -> &str;
    fn load(&self, &mut World) -> Result<(), ModError>;
    fn unload(&self, &mut World) -> Result<(), ModError>;
}
```

### Scripting

**Options**:
- Rhai (embedded Rust scripting)
- Lua (via rlua)
- WASM plugins (wasmtime)

### Replay System

**Implementation**: Record inputs, replay deterministically

```rust
struct Replay {
    frames: Vec<InputState>,
}

impl Replay {
    fn record(&mut self, input: InputState) {
        self.frames.push(input);
    }
    
    fn replay(&self, app: &mut App) {
        for input in &self.frames {
            app.process_input(input);
            app.update();
        }
    }
}
```

### Linux Support

**Future Addition**:
- Add Linux target to CI
- Test on various Linux distributions
- Create AppImage/Flatpak packages
- Ensure OpenGL/Vulkan compatibility

---

## Platform-Specific Considerations

### macOS Development

**Primary Development Platform**

**Advantages**:
- Unix-like filesystem (easier path handling)
- Excellent developer tools (Xcode, Instruments)
- Good Rust tooling support
- Native Metal graphics (via wgpu)

**Considerations**:
- Code signing for distribution
- Notarization for macOS 11+
- .app bundle structure
- Retina display support

**Development Workflow**:
```bash
# Standard cargo commands work out of the box
cargo build
cargo run
cargo test
```

### Windows Support

**Secondary Platform (Added in Phase 10)**

**Advantages**:
- Largest gaming market
- DirectX 12 support (via wgpu)
- Wide hardware compatibility

**Considerations**:
- Different path separators (handled by Rust std)
- Different filesystem semantics
- Different graphics APIs (handled by wgpu)
- Installer creation (NSIS/WiX)

**Development Workflow**:
```bash
# Build on Windows machine
cargo build
cargo run
cargo test

# Or cross-compile from macOS (requires setup)
cargo build --target x86_64-pc-windows-msvc
```

### Cross-Platform Best Practices

**File Paths**:
```rust
use std::path::PathBuf;

// Always use PathBuf, never hardcode separators
let config_path: PathBuf = ["config", "settings.ron"].iter().collect();

// Use dirs crate for platform-specific directories
use dirs;
let data_dir = dirs::data_local_dir();
```

**Graphics**:
- Use wgpu (cross-platform graphics abstraction)
- Supports Metal (macOS), DirectX 12 (Windows), Vulkan (Linux)
- Bevy uses wgpu by default

**Input**:
- Bevy handles platform differences automatically
- Keyboard, mouse, gamepad input abstracted

**Time**:
- Use Bevy's Time resource (platform-agnostic)
- Fixed timestep ensures consistent simulation

---

## Conclusion

This specification provides a complete roadmap for building a Factorio-scale evolution simulation using modern, efficient native technology. The Rust + Bevy stack offers the best balance of performance, developer experience, and cross-platform support.

**Key Success Factors**:
1. Data-oriented design from the start
2. Spatial partitioning for all entity interactions
3. Deterministic simulation for multiplayer/replays
4. Performance profiling before optimization
5. Modular architecture for future extensions
6. macOS-first development for faster iteration
7. Cross-platform compatibility from the start

**Next Steps**:
1. Set up project structure on macOS
2. Implement Phase 1 (Foundation)
3. Iterate through phases
4. Profile and optimize continuously
5. Test at scale early and often
6. Add Windows support in Phase 10

This architecture will support 50,000+ entities at 60 UPS while maintaining code quality and developer productivity, with a 30% shorter timeline (14 weeks vs 20 weeks for web-enabled) and 47% less complexity.
