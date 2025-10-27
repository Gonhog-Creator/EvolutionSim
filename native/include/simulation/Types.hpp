#pragma once

#include <cstdint>
#include <string>
#include <vector>

namespace evosim {

// Basic types
typedef float Real;
typedef uint64_t EntityID;

// 2D vector for positions, velocities, etc.
struct Vector2 {
    Real x{0};
    Real y{0};

    Vector2() = default;
    Vector2(Real x, Real y) : x(x), y(y) {}

    // Basic vector operations
    Vector2 operator+(const Vector2& other) const { return {x + other.x, y + other.y}; }
    Vector2 operator-(const Vector2& other) const { return {x - other.x, y - other.y}; }
    Vector2 operator*(Real scalar) const { return {x * scalar, y * scalar}; }
    
    Real lengthSquared() const { return x * x + y * y; }
    Real length() const { return std::sqrt(lengthSquared()); }
    
    void normalize() {
        const Real len = length();
        if (len > 0) {
            x /= len;
            y /= len;
        }
    }
};

// Tile properties
struct Tile {
    Vector2 position;          // World position (center of tile)
    Real depth{0};             // Depth below surface (meters)
    Real temperature{20.0f};   // Temperature in Celsius
    Real pressure{101325.0f};  // Pressure in Pascals
    Real oxygen{8.0f};         // Dissolved O2 in mg/L
    
    // Flags for special tile types
    static constexpr uint16_t NONE = 0;
    static constexpr uint16_t OBSTACLE = 1 << 0;
    static constexpr uint16_t SPAWN = 1 << 1;
    static constexpr uint16_t VENT = 1 << 2;
    
    uint16_t flags{NONE};
    
    bool hasFlag(uint16_t flag) const { return (flags & flag) == flag; }
    void setFlag(uint16_t flag, bool value = true) {
        if (value) flags |= flag;
        else flags &= ~flag;
    }
};

} // namespace evosim
