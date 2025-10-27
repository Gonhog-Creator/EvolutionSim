#pragma once

#include "TileGrid.hpp"
#include "Organism.hpp"
#include <vector>
#include <unordered_map>
#include <memory>
#include <cstdint>

namespace evosim {

class SimulationManager {
public:
    // Configuration structure
    struct Config {
        size_t worldWidth{100};          // Number of tiles wide
        size_t worldHeight{100};         // Number of tiles tall
        Real tileSize{1.0f};             // Meters per tile
        size_t initialPopulation{50};     // Starting number of organisms
        float timeScale{1.0f};            // Simulation speed multiplier
    };

    SimulationManager();
    ~SimulationManager();

    // Initialize the simulation with given configuration
    bool initialize(const Config& config);
    
    // Update the simulation by deltaTime seconds
    void update(Real deltaTime);
    
    // Get the tile grid (const and non-const versions)
    const TileGrid& getTileGrid() const { return *tileGrid_; }
    TileGrid& getTileGrid() { return *tileGrid_; }
    
    // Get all organisms
    const std::vector<Organism>& getOrganisms() const { return organisms_; }
    
    // Get organism by ID
    const Organism* getOrganism(EntityID id) const;
    
    // Spawn a new organism at the given position
    EntityID spawnOrganism(const Vector2& position, const Organism::Genome& genome = {});
    
    // Remove an organism by ID
    void removeOrganism(EntityID id);
    
    // Get the current simulation time
    Real getSimulationTime() const { return simulationTime_; }
    
    // Get the current population size
    size_t getPopulation() const { return organisms_.size(); }
    
    // Reset the simulation
    void reset();
    
private:
    // Simulation state
    std::unique_ptr<TileGrid> tileGrid_;
    std::vector<Organism> organisms_;
    std::unordered_map<EntityID, size_t> organismMap_; // ID to index mapping
    Real simulationTime_{0};
    Real accumulatedTime_{0};
    Config config_;
    EntityID nextID_{1}; // Start IDs at 1 (0 is invalid)
    
    // Private methods
    void processReproduction();
    void cleanupDeadOrganisms();
    void updateOrganisms(Real deltaTime);
    void processCollisions();
    
    // Generate a random genome for initial population
    Organism::Genome generateRandomGenome() const;
    
    // Get the next available entity ID
    EntityID getNextID() { return nextID_++; }
};

} // namespace evosim
