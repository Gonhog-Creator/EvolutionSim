#pragma once

#include "Types.hpp"
#include <vector>
#include <cstddef>

namespace evosim {

class TileGrid {
public:
    // Initialize grid with given dimensions (in tiles) and tile size (in meters)
    TileGrid(size_t width, size_t height, Real tileSize);
    
    // Grid dimensions
    size_t getWidth() const { return width_; }
    size_t getHeight() const { return height_; }
    Real getTileSize() const { return tileSize_; }
    
    // Access tiles
    const Tile& getTile(size_t x, size_t y) const;
    Tile& getTile(size_t x, size_t y);
    
    // World to grid coordinates
    Vector2 worldToGrid(Vector2 worldPos) const;
    
    // Grid to world coordinates (center of tile)
    Vector2 gridToWorld(size_t x, size_t y) const;
    
    // Check if grid coordinates are valid
    bool isValidPosition(size_t x, size_t y) const {
        return x < width_ && y < height_;
    }
    
    // Update physics (temperature, pressure, etc.)
    void update(Real deltaTime);
    
private:
    std::vector<Tile> tiles_;
    size_t width_;
    size_t height_;
    Real tileSize_;
    
    // Private helper methods
    void updateTemperatures(Real deltaTime);
    void updatePressures();
    void updateOxygen(Real deltaTime);
    
    // Get tile index from coordinates
    size_t getIndex(size_t x, size_t y) const { return y * width_ + x; }
};

} // namespace evosim
