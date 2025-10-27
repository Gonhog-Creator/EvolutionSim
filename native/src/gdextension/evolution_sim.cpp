#include "evolution_sim.h"
#include "simulation/SimulationManager.hpp"
#include <godot_cpp/classes/engine.hpp>
#include <godot_cpp/classes/rendering_server.hpp>
#include <godot_cpp/classes/rendering_server.hpp>
#include <godot_cpp/classes/rendering_server.hpp>

using namespace godot;

EvolutionSim::EvolutionSim() {
    // Initialize any default values
}

EvolutionSim::~EvolutionSim() {
    stop_simulation();
}

void EvolutionSim::_bind_methods() {
    // Register methods exposed to GDScript
    ClassDB::bind_method(D_METHOD("start_simulation", "width", "height", "tile_size"), &EvolutionSim::start_simulation);
    ClassDB::bind_method(D_METHOD("stop_simulation"), &EvolutionSim::stop_simulation);
    ClassDB::bind_method(D_METHOD("step_simulation", "delta"), &EvolutionSim::step_simulation);
    
    // Properties
    ClassDB::bind_method(D_METHOD("get_population"), &EvolutionSim::get_population);
    ClassDB::bind_method(D_METHOD("get_simulation_time"), &EvolutionSim::get_simulation_time);
    ClassDB::bind_method(D_METHOD("is_running"), &EvolutionSim::is_running);
    
    // Debug/visualization
    ClassDB::bind_method(D_METHOD("get_tile_data", "x", "y"), &EvolutionSim::get_tile_data);
    ClassDB::bind_method(D_METHOD("get_organism_data"), &EvolutionSim::get_organism_data);
    
    // Configuration
    ClassDB::bind_method(D_METHOD("set_time_scale", "scale"), &EvolutionSim::set_time_scale);
    ClassDB::bind_method(D_METHOD("get_time_scale"), &EvolutionSim::get_time_scale);
    
    // Property registration
    ADD_PROPERTY(PropertyInfo(Variant::FLOAT, "time_scale", PROPERTY_HINT_RANGE, "0.1,10,0.1"), "set_time_scale", "get_time_scale");
}

void EvolutionSim::_ready() {
    // Called when the node enters the scene tree
    if (Engine::get_singleton()->is_editor_hint()) {
        return; // Skip initialization in the editor
    }
    
    // Start with a default simulation size if not already started
    if (!is_running_) {
        start_simulation(100, 100, 16.0);
    }
}

void EvolutionSim::_process(double delta) {
    if (!is_running_ || Engine::get_singleton()->is_editor_hint()) {
        return;
    }
    
    // Update the simulation
    step_simulation(static_cast<float>(delta));
    
    // Queue a redraw
    queue_redraw();
}

void EvolutionSim::_draw() {
    if (!is_running_) {
        return;
    }
    
    // Draw debug overlay if enabled
    if (draw_debug_) {
        draw_debug_overlay();
    }
    
    // Draw organisms
    draw_organisms();
}

void EvolutionSim::start_simulation(int width, int height, float tile_size) {
    if (is_running_) {
        stop_simulation();
    }
    
    // Initialize the simulation
    evosim::SimulationManager::Config config;
    config.worldWidth = width;
    config.worldHeight = height;
    config.tileSize = tile_size;
    config.initialPopulation = 50;
    config.timeScale = time_scale_;
    
    simulation_ = std::make_unique<evosim::SimulationManager>();
    if (simulation_->initialize(config)) {
        is_running_ = true;
    }
    
    // Update the viewport
    queue_redraw();
}

void EvolutionSim::stop_simulation() {
    if (simulation_) {
        simulation_.reset();
    }
    is_running_ = false;
}

void EvolutionSim::step_simulation(float delta) {
    if (!is_running_ || !simulation_) {
        return;
    }
    
    // Update the simulation with scaled delta time
    simulation_->update(delta * time_scale_);
}

int EvolutionSim::get_population() const {
    return is_running_ ? static_cast<int>(simulation_->getPopulation()) : 0;
}

float EvolutionSim::get_simulation_time() const {
    return is_running_ ? simulation_->getSimulationTime() : 0.0f;
}

bool EvolutionSim::is_running() const {
    return is_running_;
}

Dictionary EvolutionSim::get_tile_data(int x, int y) const {
    Dictionary result;
    
    if (!is_running_ || !simulation_) {
        return result;
    }
    
    try {
        const auto& tile = simulation_->getTileGrid().getTile(x, y);
        result["temperature"] = tile.temperature;
        result["pressure"] = tile.pressure;
        result["oxygen"] = tile.oxygen;
        result["depth"] = tile.depth;
    } catch (...) {
        // Tile out of bounds
    }
    
    return result;
}

Array EvolutionSim::get_organism_data() const {
    Array result;
    
    if (!is_running_ || !simulation_) {
        return result;
    }
    
    const auto& organisms = simulation_->getOrganisms();
    for (const auto& org : organisms) {
        Dictionary org_data;
        auto pos = to_godot_pos(org.getPosition());
        
        org_data["id"] = static_cast<int64_t>(org.getID());
        org_data["x"] = pos.x;
        org_data["y"] = pos.y;
        org_data["energy"] = org.getEnergy();
        org_data["alive"] = (org.getState() != evosim::Organism::State::Dead);
        
        result.push_back(org_data);
    }
    
    return result;
}

void EvolutionSim::set_time_scale(float scale) {
    time_scale_ = MAX(0.1f, scale);
    if (simulation_) {
        // Update simulation time scale if running
        // (Note: You'll need to add a method to SimulationManager to update this)
    }
}

float EvolutionSim::get_time_scale() const {
    return time_scale_;
}

// Helper methods
Vector2 EvolutionSim::to_godot_pos(const evosim::Vector2& pos) const {
    return Vector2(pos.x, pos.y);
}

evosim::Vector2 EvolutionSim::from_godot_pos(const Vector2& pos) const {
    return evosim::Vector2(pos.x, pos.y);
}

void EvolutionSim::draw_debug_overlay() {
    if (!is_running_ || !simulation_) {
        return;
    }
    
    // Draw a simple grid and tile information
    const auto& grid = simulation_->getTileGrid();
    float tile_size = grid.getTileSize();
    
    // Draw grid lines
    for (size_t x = 0; x <= grid.getWidth(); ++x) {
        float x_pos = x * tile_size;
        draw_line(
            Vector2(x_pos, 0),
            Vector2(x_pos, grid.getHeight() * tile_size),
            Color(1, 1, 1, 0.1f)
        );
    }
    
    for (size_t y = 0; y <= grid.getHeight(); ++y) {
        float y_pos = y * tile_size;
        draw_line(
            Vector2(0, y_pos),
            Vector2(grid.getWidth() * tile_size, y_pos),
            Color(1, 1, 1, 0.1f)
        );
    }
    
    // Draw temperature gradient
    for (size_t y = 0; y < grid.getHeight(); y += 4) {
        for (size_t x = 0; x < grid.getWidth(); x += 4) {
            const auto& tile = grid.getTile(x, y);
            // Map temperature to color (blue = cold, red = hot)
            float temp_norm = (tile.temperature - 0.0f) / 50.0f;
            temp_norm = CLAMP(temp_norm, 0.0f, 1.0f);
            
            Color color;
            if (temp_norm < 0.5f) {
                // Blue to cyan
                color.r = 0.0f;
                color.g = temp_norm * 2.0f;
                color.b = 1.0f - temp_norm * 0.5f;
            } else {
                // Cyan to red
                color.r = (temp_norm - 0.5f) * 2.0f;
                color.g = 1.0f - (temp_norm - 0.5f) * 2.0f;
                color.b = 1.0f - (temp_norm - 0.5f) * 2.0f;
            }
            color.a = 0.3f;
            
            draw_rect(
                Rect2(x * tile_size, y * tile_size, tile_size * 4, tile_size * 4),
                color
            );
        }
    }
}

void EvolutionSim::draw_organisms() {
    if (!is_running_ || !simulation_) {
        return;
    }
    
    const auto& organisms = simulation_->getOrganisms();
    const float tile_size = simulation_->getTileGrid().getTileSize();
    
    for (const auto& org : organisms) {
        if (org.getState() == evosim::Organism::State::Dead) {
            continue;
        }
        
        // Get organism position and color from genome
        auto pos = to_godot_pos(org.getPosition());
        const auto& genome = org.getGenome();
        
        // Create color from genome
        Color color(
            genome.colorR,
            genome.colorG,
            genome.colorB,
            0.8f
        );
        
        // Draw organism as a circle
        float size = 4.0f * genome.size;
        draw_circle(pos, size, color);
        
        // Draw direction indicator
        Vector2 dir(cos(org.getRotation()), sin(org.getRotation()));
        draw_line(pos, pos + dir * size * 1.5f, Color(1, 1, 1, 0.8f), 1.0f);
    }
}
