#pragma once

#include "Types.hpp"
#include <cstdint>
#include <string>

namespace evosim {

class Organism {
public:
    // Genome structure (simplified for initial version)
    struct Genome {
        // Physical traits
        float size{1.0f};          // Size multiplier
        float speed{1.0f};         // Movement speed
        float metabolism{1.0f};    // Energy consumption rate
        float visionRange{5.0f};   // How far it can see
        
        // Color (RGB)
        float colorR{0.5f};
        float colorG{0.5f};
        float colorB{0.5f};
        
        // Neural network weights (placeholder for now)
        std::vector<float> neuralWeights;
        
        // Convert genome to a unique hash string
        std::string toHash() const;
        
        // Create a mutated copy of this genome
        Genome mutate(float mutationRate) const;
    };
    
    // Lifecycle states
    enum class State {
        Active,
        Reproducing,
        Dead
    };

    Organism(EntityID id, const Vector2& position, const Genome& genome);
    
    // Getters
    EntityID getID() const { return id_; }
    const Vector2& getPosition() const { return position_; }
    const Genome& getGenome() const { return genome_; }
    float getEnergy() const { return energy_; }
    State getState() const { return state_; }
    
    // Update organism state
    void update(float deltaTime);
    
    // Apply forces/movement
    void applyForce(const Vector2& force);
    
    // Energy management
    void consumeEnergy(float amount) { energy_ -= amount; }
    void addEnergy(float amount) { energy_ += amount; }
    
    // Check if organism can reproduce
    bool canReproduce() const { return energy_ > 2.0f; }
    
    // Create offspring with genetic variation
    Organism reproduce(EntityID newID) const;
    
private:
    EntityID id_;
    Vector2 position_;
    Vector2 velocity_{0, 0};
    Genome genome_;
    float energy_{1.0f};
    float age_{0.0f};
    State state_{State::Active};
    
    // Internal update methods
    void updateMovement(float deltaTime);
    void updateEnergy(float deltaTime);
    void updateNeuralNetwork();
    
    // Neural network outputs (simplified for now)
    Vector2 desiredDirection_{0, 0};
    float desiredSpeed_{0.0f};
    
    // Constants
    static constexpr float MAX_SPEED = 5.0f;
    static constexpr float MAX_FORCE = 0.1f;
    static constexpr float ENERGY_CONSUMPTION_RATE = 0.1f;
    static constexpr float REPRODUCTION_COST = 1.0f;
};

} // namespace evosim
