#include "simulation/SimulationManager.hpp"
#include <random>
#include <algorithm>

namespace evosim {

SimulationManager::SimulationManager() = default;

SimulationManager::~SimulationManager() = default;

bool SimulationManager::initialize(const Config& config) {
    config_ = config;
    
    // Create tile grid
    tileGrid_ = std::make_unique<TileGrid>(
        config_.worldWidth,
        config_.worldHeight,
        config_.tileSize
    );
    
    // Initialize random number generation
    std::random_device rd;
    std::mt19937 gen(rd());
    std::uniform_real_distribution<float> posX(0, config_.worldWidth * config_.tileSize);
    std::uniform_real_distribution<float> posY(0, config_.worldHeight * config_.tileSize);
    
    // Create initial population
    organisms_.reserve(config_.initialPopulation * 2); // Reserve extra space
    for (size_t i = 0; i < config_.initialPopulation; ++i) {
        Vector2 position(posX(gen), posY(gen));
        spawnOrganism(position, generateRandomGenome());
    }
    
    // Set up initial environment (e.g., temperature gradient, oxygen levels)
    initializeEnvironment();
    
    return true;
}

void SimulationManager::update(Real deltaTime) {
    // Scale deltaTime by time scale
    deltaTime *= config_.timeScale;
    
    // Update simulation time
    simulationTime_ += deltaTime;
    
    // Update environment (tile grid)
    tileGrid_->update(deltaTime);
    
    // Update organisms
    updateOrganisms(deltaTime);
    
    // Handle reproduction
    processReproduction();
    
    // Clean up dead organisms
    cleanupDeadOrganisms();
    
    // Process collisions and other interactions
    processCollisions();
}

const Organism* SimulationManager::getOrganism(EntityID id) const {
    auto it = organismMap_.find(id);
    return (it != organismMap_.end()) ? &organisms_[it->second] : nullptr;
}

EntityID SimulationManager::spawnOrganism(const Vector2& position, const Organism::Genome& genome) {
    EntityID id = getNextID();
    organisms_.emplace_back(id, position, genome);
    organismMap_[id] = organisms_.size() - 1;
    return id;
}

void SimulationManager::removeOrganism(EntityID id) {
    auto it = organismMap_.find(id);
    if (it != organismMap_.end()) {
        size_t index = it->second;
        organismMap_.erase(it);
        
        // Swap with last element and pop
        if (index < organisms_.size() - 1) {
            std::swap(organisms_[index], organisms_.back());
            organismMap_[organisms_[index].getID()] = index;
        }
        
        organisms_.pop_back();
    }
}

void SimulationManager::reset() {
    organisms_.clear();
    organismMap_.clear();
    simulationTime_ = 0;
    nextID_ = 1;
    
    // Reinitialize with current config
    initialize(config_);
}

void SimulationManager::processReproduction() {
    // Temporary vector for new organisms
    std::vector<Organism> newOrganisms;
    
    // Find organisms that can reproduce
    for (auto& organism : organisms_) {
        if (organism.canReproduce() && organism.getState() == Organism::State::Reproducing) {
            // Create offspring
            Organism offspring = organism.reproduce(getNextID());
            newOrganisms.push_back(std::move(offspring));
            
            // Reset reproduction state
            organism = std::move(Organism(
                organism.getID(),
                organism.getPosition(),
                organism.getGenome()
            ));
        }
    }
    
    // Add new organisms to the simulation
    for (auto& organism : newOrganisms) {
        EntityID id = organism.getID();
        organisms_.push_back(std::move(organism));
        organismMap_[id] = organisms_.size() - 1;
    }
}

void SimulationManager::cleanupDeadOrganisms() {
    // Remove dead organisms
    organisms_.erase(
        std::remove_if(
            organisms_.begin(),
            organisms_.end(),
            [](const Organism& org) { return org.getState() == Organism::State::Dead; }
        ),
        organisms_.end()
    );
    
    // Rebuild the ID map
    organismMap_.clear();
    for (size_t i = 0; i < organisms_.size(); ++i) {
        organismMap_[organisms_[i].getID()] = i;
    }
}

void SimulationManager::updateOrganisms(Real deltaTime) {
    // Update all organisms
    for (auto& organism : organisms_) {
        organism.update(deltaTime);
        
        // Get tile for environment effects
        Vector2 pos = organism.getPosition();
        auto tilePos = tileGrid_->worldToGrid(pos);
        
        if (tileGrid_->isValidPosition(tilePos.x, tilePos.y)) {
            const auto& tile = tileGrid_->getTile(tilePos.x, tilePos.y);
            
            // Apply environment effects (e.g., temperature, oxygen)
            // This is a simplified version - expand as needed
            
            // Example: Energy gain from oxygen (simplified)
            float oxygenFactor = tile.oxygen / 10.0f; // Normalize
            organism.addEnergy(oxygenFactor * deltaTime * 0.1f);
            
            // Example: Temperature stress (simplified)
            float tempStress = std::abs(tile.temperature - 20.0f) / 10.0f; // 20°C is ideal
            organism.consumeEnergy(tempStress * deltaTime * 0.05f);
        }
    }
}

void SimulationManager::processCollisions() {
    // Simple collision detection and response
    // In a real implementation, use spatial partitioning for efficiency
    
    // This is a placeholder - implement proper collision handling based on your needs
    for (size_t i = 0; i < organisms_.size(); ++i) {
        auto& org = organisms_[i];
        
        // Boundary checks
        Vector2 pos = org.getPosition();
        bool outOfBounds = false;
        
        if (pos.x < 0) { pos.x = 0; outOfBounds = true; }
        if (pos.y < 0) { pos.y = 0; outOfBounds = true; }
        if (pos.x >= config_.worldWidth * config_.tileSize) {
            pos.x = config_.worldWidth * config_.tileSize - 0.1f;
            outOfBounds = true;
        }
        if (pos.y >= config_.worldHeight * config_.tileSize) {
            pos.y = config_.worldHeight * config_.tileSize - 0.1f;
            outOfBounds = true;
        }
        
        if (outOfBounds) {
            // Simple bounce
            org = Organism(org.getID(), pos, org.getGenome());
        }
    }
    
    // TODO: Implement organism-organism interactions
}

void SimulationManager::initializeEnvironment() {
    // Set up initial temperature gradient (warmer at top, colder at bottom)
    for (size_t y = 0; y < config_.worldHeight; ++y) {
        float temp = 25.0f - (static_cast<float>(y) / config_.worldHeight) * 20.0f;
        for (size_t x = 0; x < config_.worldWidth; ++x) {
            auto& tile = tileGrid_->getTile(x, y);
            tile.temperature = temp;
            tile.depth = y * 0.1f; // Depth increases as we go down
            
            // Add some random thermal vents
            if ((x % 20 == 0) && (y % 20 == 0) && (y > 10)) {
                tile.setFlag(Tile::VENT, true);
                tile.temperature = 80.0f; // Hot vent
            }
            
            // Set initial oxygen levels
            tile.oxygen = 8.0f; // mg/L
        }
    }
}

Organism::Genome SimulationManager::generateRandomGenome() const {
    std::random_device rd;
    std::mt19937 gen(rd());
    std::uniform_real_distribution<float> dist(0.5f, 1.5f);
    std::uniform_real_distribution<float> colorDist(0.2f, 0.8f);
    
    Organism::Genome genome;
    
    // Randomize traits
    genome.size = dist(gen);
    genome.speed = dist(gen);
    genome.metabolism = dist(gen);
    genome.visionRange = 3.0f + dist(gen) * 4.0f;
    
    // Random color
    genome.colorR = colorDist(gen);
    genome.colorG = colorDist(gen);
    genome.colorB = colorDist(gen);
    
    return genome;
}

} // namespace evosim
