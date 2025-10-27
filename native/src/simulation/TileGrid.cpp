#include "simulation/TileGrid.hpp"
#include <algorithm>
#include <cmath>

namespace evosim {

TileGrid::TileGrid(size_t width, size_t height, Real tileSize)
    : width_(width)
    , height_(height)
    , tileSize_(tileSize)
    , tiles_(width * height) {
    
    // Initialize tile positions
    for (size_t y = 0; y < height_; ++y) {
        for (size_t x = 0; x < width_; ++x) {
            auto& tile = getTile(x, y);
            tile.position = gridToWorld(x, y);
        }
    }
}

const Tile& TileGrid::getTile(size_t x, size_t y) const {
    return tiles_[getIndex(x, y)];
}

Tile& TileGrid::getTile(size_t x, size_t y) {
    return const_cast<Tile&>(const_cast<const TileGrid*>(this)->getTile(x, y));
}

Vector2 TileGrid::worldToGrid(Vector2 worldPos) const {
    return {
        std::floor(worldPos.x / tileSize_),
        std::floor(worldPos.y / tileSize_)
    };
}

Vector2 TileGrid::gridToWorld(size_t x, size_t y) const {
    return {
        (x + 0.5f) * tileSize_,
        (y + 0.5f) * tileSize_
    };
}

void TileGrid::update(Real deltaTime) {
    updateTemperatures(deltaTime);
    updatePressures();
    updateOxygen(deltaTime);
}

void TileGrid::updateTemperatures(Real deltaTime) {
    // Simple diffusion model
    const Real thermalDiffusivity = 1e-6f; // m²/s
    const Real dt = deltaTime;
    const Real dx = tileSize_;
    const Real alpha = thermalDiffusivity * dt / (dx * dx);
    
    // Update temperatures (explicit method)
    std::vector<Real> newTemps(width_ * height_);
    
    for (size_t y = 0; y < height_; ++y) {
        for (size_t x = 0; x < width_; ++x) {
            if (getTile(x, y).hasFlag(Tile::VENT)) {
                // Vents maintain high temperature
                newTemps[getIndex(x, y)] = 350.0f; // ~80°C for hydrothermal vents
                continue;
            }
            
            // Skip boundary conditions for now
            if (x == 0 || x == width_ - 1 || y == 0 || y == height_ - 1) {
                newTemps[getIndex(x, y)] = getTile(x, y).temperature;
                continue;
            }
            
            // Laplacian (5-point stencil)
            const Real center = getTile(x, y).temperature;
            const Real left = getTile(x - 1, y).temperature;
            const Real right = getTile(x + 1, y).temperature;
            const Real up = getTile(x, y - 1).temperature;
            const Real down = getTile(x, y + 1).temperature;
            
            // Update with diffusion
            newTemps[getIndex(x, y)] = center + alpha * (left + right + up + down - 4 * center);
        }
    }
    
    // Apply new temperatures
    for (size_t i = 0; i < tiles_.size(); ++i) {
        tiles_[i].temperature = newTemps[i];
    }
}

void TileGrid::updatePressures() {
    // Simple hydrostatic pressure model
    const Real waterDensity = 1025.0f; // kg/m³
    const Real gravity = 9.81f;        // m/s²
    const Real atmosphericPressure = 101325.0f; // Pa
    
    for (auto& tile : tiles_) {
        tile.pressure = atmosphericPressure + waterDensity * gravity * tile.depth;
    }
}

void TileGrid::updateOxygen(Real deltaTime) {
    // Simple oxygen diffusion and consumption model
    const Real oxygenDiffusivity = 2.1e-5f; // m²/s
    const Real dt = deltaTime;
    const Real dx = tileSize_;
    const Real alpha = oxygenDiffusivity * dt / (dx * dx);
    
    std::vector<Real> newOxygen(width_ * height_);
    
    for (size_t y = 0; y < height_; ++y) {
        for (size_t x = 0; x < width_; ++x) {
            // Skip boundary conditions for now
            if (x == 0 || x == width_ - 1 || y == 0 || y == height_ - 1) {
                newOxygen[getIndex(x, y)] = getTile(x, y).oxygen;
                continue;
            }
            
            // Laplacian (5-point stencil)
            const Real center = getTile(x, y).oxygen;
            const Real left = getTile(x - 1, y).oxygen;
            const Real right = getTile(x + 1, y).oxygen;
            const Real up = getTile(x, y - 1).oxygen;
            const Real down = getTile(x, y + 1).oxygen;
            
            // Update with diffusion and temperature-dependent saturation
            Real delta = alpha * (left + right + up + down - 4 * center);
            
            // Temperature-dependent saturation (simplified)
            const Real temp = getTile(x, y).temperature;
            const Real saturation = 14.6f - 0.39f * temp + 0.01f * temp * temp;
            
            // Reaeration at surface (y=0)
            if (y == 1) {
                const Real reaerationRate = 0.1f;
                delta += reaerationRate * (saturation - center) * dt;
            }
            
            newOxygen[getIndex(x, y)] = std::max(0.0f, center + delta);
        }
    }
    
    // Apply new oxygen levels
    for (size_t i = 0; i < tiles_.size(); ++i) {
        tiles_[i].oxygen = newOxygen[i];
    }
}

} // namespace evosim
