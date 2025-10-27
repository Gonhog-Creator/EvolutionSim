#include "simulation/Organism.hpp"
#include <algorithm>
#include <random>
#include <sstream>
#include <iomanip>
#include <functional>

namespace evosim {

// Helper function to generate a simple hash from genome data
static std::string hashGenome(const Organism::Genome& genome) {
    // In a real implementation, use a proper hash function
    std::hash<float> hasher;
    size_t hash = 0;
    
    // Combine hashes of all genome fields
    hash ^= hasher(genome.size) + 0x9e3779b9 + (hash << 6) + (hash >> 2);
    hash ^= hasher(genome.speed) + 0x9e3779b9 + (hash << 6) + (hash >> 2);
    hash ^= hasher(genome.metabolism) + 0x9e3779b9 + (hash << 6) + (hash >> 2);
    hash ^= hasher(genome.visionRange) + 0x9e3779b9 + (hash << 6) + (hash >> 2);
    hash ^= hasher(genome.colorR) + 0x9e3779b9 + (hash << 6) + (hash >> 2);
    hash ^= hasher(genome.colorG) + 0x9e3779b9 + (hash << 6) + (hash >> 2);
    hash ^= hasher(genome.colorB) + 0x9e3779b9 + (hash << 6) + (hash >> 2);
    
    // Convert to hex string
    std::stringstream ss;
    ss << std::hex << std::setw(16) << std::setfill('0') << hash;
    return ss.str();
}

std::string Organism::Genome::toHash() const {
    return hashGenome(*this);
}

Organism::Genome Organism::Genome::mutate(float mutationRate) const {
    static std::random_device rd;
    static std::mt19937 gen(rd());
    std::uniform_real_distribution<float> dist(0.0f, 1.0f);
    std::normal_distribution<float> normalDist(0.0f, 0.1f);
    
    Genome mutated = *this;
    
    // Mutate each trait with given probability
    auto maybeMutate = [&](float& value, float scale = 1.0f) {
        if (dist(gen) < mutationRate) {
            value = std::max(0.1f, value + normalDist(gen) * scale);
        }
    };
    
    // Mutate basic traits
    maybeMutate(mutated.size);
    maybeMutate(mutated.speed);
    maybeMutate(mutated.metabolism);
    maybeMutate(mutated.visionRange, 0.5f);
    
    // Mutate color (slightly)
    maybeMutate(mutated.colorR, 0.05f);
    maybeMutate(mutated.colorG, 0.05f);
    maybeMutate(mutated.colorB, 0.05f);
    
    // Clamp color values
    auto clamp = [](float& v) { v = std::max(0.0f, std::min(1.0f, v)); };
    clamp(mutated.colorR);
    clamp(mutated.colorG);
    clamp(mutated.colorB);
    
    return mutated;
}

Organism::Organism(EntityID id, const Vector2& position, const Genome& genome)
    : id_(id)
    , position_(position)
    , genome_(genome)
    , energy_(1.0f) {
    
    // Initialize with random direction
    std::random_device rd;
    std::mt19937 gen(rd());
    std::uniform_real_distribution<float> angleDist(0.0f, 2.0f * 3.14159f);
    
    float angle = angleDist(gen);
    desiredDirection_ = Vector2(std::cos(angle), std::sin(angle));
}

void Organism::update(float deltaTime) {
    if (state_ == State::Dead) return;
    
    // Update age and check for death
    age_ += deltaTime;
    if (energy_ <= 0.0f) {
        state_ = State::Dead;
        return;
    }
    
    // Update neural network (simple random movement for now)
    updateNeuralNetwork();
    
    // Update movement
    updateMovement(deltaTime);
    
    // Update energy
    updateEnergy(deltaTime);
    
    // Check for reproduction
    if (state_ == State::Active && canReproduce() && (rand() % 1000) < 2) {
        state_ = State::Reproducing;
    }
}

void Organism::updateMovement(float deltaTime) {
    // Apply desired movement
    Vector2 desiredVelocity = desiredDirection_ * (desiredSpeed_ * genome_.speed * MAX_SPEED);
    Vector2 steering = desiredVelocity - velocity_;
    
    // Limit steering force
    if (steering.lengthSquared() > MAX_FORCE * MAX_FORCE) {
        steering.normalize();
        steering = steering * MAX_FORCE;
    }
    
    // Apply steering
    velocity_ = velocity_ + steering;
    
    // Limit speed
    float speed = velocity_.length();
    if (speed > MAX_SPEED * genome_.speed) {
        velocity_ = velocity_ * (MAX_SPEED * genome_.speed / speed);
    }
    
    // Update position
    position_ = position_ + velocity_ * deltaTime;
}

void Organism::updateEnergy(float deltaTime) {
    // Base energy consumption based on size and speed
    float consumption = genome_.metabolism * ENERGY_CONSUMPTION_RATE * deltaTime;
    
    // Additional cost for moving
    float speed = velocity_.length();
    consumption += speed * 0.1f * deltaTime;
    
    energy_ -= consumption;
    
    // Clamp energy
    energy_ = std::max(0.0f, energy_);
}

void Organism::updateNeuralNetwork() {
    // Simple random walk behavior for now
    // In a real implementation, this would use the neural network weights
    static std::random_device rd;
    static std::mt19937 gen(rd());
    std::uniform_real_distribution<float> dist(-0.1f, 0.1f);
    
    // Slightly adjust direction
    desiredDirection_.x += dist(gen);
    desiredDirection_.y += dist(gen);
    desiredDirection_.normalize();
    
    // Randomly change speed
    static int counter = 0;
    if (counter++ % 60 == 0) {
        desiredSpeed_ = 0.5f + (dist(gen) + 0.5f);
        desiredSpeed_ = std::max(0.0f, std::min(1.0f, desiredSpeed_));
    }
}

void Organism::applyForce(const Vector2& force) {
    velocity_ = velocity_ + force;
}

Organism Organism::reproduce(EntityID newID) const {
    // Create offspring with mutated genome
    Genome childGenome = genome_.mutate(0.1f); // 10% mutation rate
    
    // Create offspring near parent
    Vector2 offset(
        (rand() % 100 - 50) * 0.01f,
        (rand() % 100 - 50) * 0.01f
    );
    
    Organism child(newID, position_ + offset, childGenome);
    
    // Split energy with offspring
    child.energy_ = energy_ * 0.5f;
    energy_ *= 0.5f;
    
    return child;
}

} // namespace evosim
