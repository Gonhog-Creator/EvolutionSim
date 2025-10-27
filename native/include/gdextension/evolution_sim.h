#ifndef EVOLUTION_SIM_H
#define EVOLUTION_SIM_H

#include <godot_cpp/classes/ref_counted.hpp>
#include <godot_cpp/core/binder_common.hpp>
#include <godot_cpp/variant/array.hpp>
#include <godot_cpp/variant/dictionary.hpp>
#include <godot_cpp/classes/node2d.hpp>

namespace evosim {
    class SimulationManager;
}

class EvolutionSim : public godot::Node2D {
    GDCLASS(EvolutionSim, godot::Node2D)

public:
    EvolutionSim();
    ~EvolutionSim();

    // Godot lifecycle methods
    void _ready() override;
    void _process(double delta) override;
    void _draw() override;

    // Public API
    void start_simulation(int width, int height, float tile_size);
    void stop_simulation();
    void step_simulation(float delta);
    
    // Getters
    int get_population() const;
    float get_simulation_time() const;
    bool is_running() const;
    
    // Debug/visualization
    Dictionary get_tile_data(int x, int y) const;
    Array get_organism_data() const;
    
    // Configuration
    void set_time_scale(float scale);
    float get_time_scale() const;

protected:
    static void _bind_methods();

private:
    std::unique_ptr<evosim::SimulationManager> simulation_;
    bool is_running_ = false;
    float time_scale_ = 1.0f;
    
    // Visualization settings
    bool draw_debug_ = true;
    
    // Convert between simulation and Godot coordinates
    godot::Vector2 to_godot_pos(const evosim::Vector2& pos) const;
    evosim::Vector2 from_godot_pos(const godot::Vector2& pos) const;
    
    // Debug drawing
    void draw_debug_overlay();
    void draw_organisms();
};

#endif // EVOLUTION_SIM_H
