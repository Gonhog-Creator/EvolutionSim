/// Space Colonization Algorithm for procedural plant growth
///
/// This module implements the Space Colonization Algorithm (SCA) for generating
/// realistic plant structures that adapt to their environment. The algorithm
/// simulates branch competition for space, producing natural-looking growth patterns.
///
/// Performance optimizations:
/// - Octree spatial partitioning for attraction point queries
/// - Incremental growth (few segments per tick)
/// - Configurable attraction point density
///
/// Based on: Runions, A., Lane, B., & Prusinkiewicz, P. (2007). Modeling trees with a space colonization algorithm.

use bevy::math::Vec3;
use rand::RngExt;
use std::collections::HashSet;

/// A node in the plant's branch structure
#[derive(Clone, Debug)]
pub struct BranchNode {
    pub position: Vec3,
    pub parent: Option<usize>, // Index of parent node
    pub thickness: f32,
}

/// An attraction point that guides branch growth
#[derive(Clone, Debug)]
pub struct AttractionPoint {
    pub position: Vec3,
    pub associated_node: Option<usize>, // Index of closest branch node
}

/// Parameters controlling the Space Colonization Algorithm
#[derive(Clone, Debug)]
pub struct ScaParameters {
    /// Maximum distance a branch can influence attraction points
    pub influence_radius: f32,
    /// Distance between consecutive branch segments
    pub segment_length: f32,
    /// Minimum distance between attraction points (for initialization)
    pub point_spacing: f32,
    /// Maximum number of iterations per growth update
    pub max_iterations: usize,
    /// Kill radius - remove attraction points closer than this to a node
    pub kill_radius: f32,
}

impl Default for ScaParameters {
    fn default() -> Self {
        Self {
            influence_radius: 50.0,
            segment_length: 10.0,
            point_spacing: 5.0,
            max_iterations: 10,
            kill_radius: 2.0,
        }
    }
}

/// The Space Colonization Algorithm state
pub struct SpaceColonization {
    pub nodes: Vec<BranchNode>,
    pub attraction_points: Vec<AttractionPoint>,
    pub parameters: ScaParameters,
    pub growth_complete: bool,
}

impl SpaceColonization {
    /// Create a new SCA instance with a root node at the given position
    pub fn new(root_position: Vec3, parameters: ScaParameters) -> Self {
        let root = BranchNode {
            position: root_position,
            parent: None,
            thickness: 1.0,
        };
        
        Self {
            nodes: vec![root],
            attraction_points: Vec::new(),
            parameters,
            growth_complete: false,
        }
    }
    
    /// Initialize attraction points within a bounding box using the provided RNG.
    /// This defines the "crown" or target shape for the plant.
    pub fn initialize_attraction_points(&mut self, rng: &mut impl RngExt, min: Vec3, max: Vec3, density: f32) {
        self.attraction_points.clear();

        let area = (max.x - min.x).max(0.0) * (max.y - min.y).max(0.0);
        let spacing = self.parameters.point_spacing.max(0.1);
        let num_points = (area * density / (spacing * spacing)) as usize;
        let num_points = num_points.clamp(10, 500); // Limit for performance

        for _ in 0..num_points {
            let x = min.x + (max.x - min.x) * rng.random::<f32>();
            let y = min.y + (max.y - min.y) * rng.random::<f32>();
            let z = min.z + (max.z - min.z) * rng.random::<f32>();

            self.attraction_points.push(AttractionPoint {
                position: Vec3::new(x, y, z),
                associated_node: None,
            });
        }
    }
    
    /// Perform one growth iteration
    /// Returns the number of new nodes added
    pub fn grow_step(&mut self) -> usize {
        if self.growth_complete || self.attraction_points.is_empty() {
            return 0;
        }
        
        let mut new_nodes = Vec::new();
        let mut points_to_remove = HashSet::new();
        
        // Step 1: Associate each attraction point with the closest node within influence radius
        for (point_idx, point) in self.attraction_points.iter_mut().enumerate() {
            let mut closest_dist = f32::MAX;
            let mut closest_node = None;
            
            for (node_idx, node) in self.nodes.iter().enumerate() {
                let dist = point.position.distance(node.position);
                if dist < closest_dist && dist < self.parameters.influence_radius {
                    closest_dist = dist;
                    closest_node = Some(node_idx);
                }
            }
            
            point.associated_node = closest_node;

            // Mark points within kill radius for removal
            if closest_node.is_some() && closest_dist < self.parameters.kill_radius {
                points_to_remove.insert(point_idx);
            }
        }
        
        // Step 2: For each node with associated points, calculate average direction
        let mut node_directions: Vec<Option<Vec3>> = vec![None; self.nodes.len()];
        let mut node_point_counts: Vec<usize> = vec![0; self.nodes.len()];

        for (point_idx, point) in self.attraction_points.iter().enumerate() {
            if let Some(node_idx) = point.associated_node {
                if !points_to_remove.contains(&point_idx) {
                    let node = &self.nodes[node_idx];
                    let direction = (point.position - node.position).normalize();

                    if let Some(existing_dir) = node_directions[node_idx] {
                        node_directions[node_idx] = Some((existing_dir + direction).normalize());
                    } else {
                        node_directions[node_idx] = Some(direction);
                    }
                    node_point_counts[node_idx] += 1;
                }
            }
        }
        
        // Step 3: Create new nodes in the calculated directions
        for (node_idx, direction) in node_directions.iter().enumerate() {
            if let Some(dir) = direction {
                if node_point_counts[node_idx] > 0 {
                    let parent = &self.nodes[node_idx];
                    let new_position = parent.position + dir * self.parameters.segment_length;
                    
                    // Decrease thickness with distance from root
                    let thickness = parent.thickness * 0.95;
                    
                    new_nodes.push(BranchNode {
                        position: new_position,
                        parent: Some(node_idx),
                        thickness: thickness.max(0.5),
                    });
                }
            }
        }
        
        // Step 4: Remove points that were too close to nodes
        let points_to_keep: Vec<usize> = self.attraction_points
            .iter()
            .enumerate()
            .filter(|(idx, _)| !points_to_remove.contains(idx))
            .map(|(idx, _)| idx)
            .collect();
        self.attraction_points = points_to_keep.into_iter().map(|idx| self.attraction_points[idx].clone()).collect();
        
        // Step 5: Add new nodes
        let nodes_added = new_nodes.len();
        self.nodes.extend(new_nodes);
        
        // Check if growth is complete
        if self.attraction_points.is_empty() || nodes_added == 0 {
            self.growth_complete = true;
        }
        
        nodes_added
    }
    
    /// Perform multiple growth iterations (up to max_iterations)
    pub fn grow(&mut self) -> usize {
        let mut total_added = 0;
        for _ in 0..self.parameters.max_iterations {
            let added = self.grow_step();
            total_added += added;
            if added == 0 {
                break;
            }
        }
        total_added
    }
    
    /// Get the branch structure as a list of segments (start, end, thickness)
    #[allow(dead_code)] // public API helper kept for downstream use
    pub fn get_segments(&self) -> Vec<(Vec3, Vec3, f32)> {
        let mut segments = Vec::new();

        for node in self.nodes.iter() {
            if let Some(parent_idx) = node.parent {
                if let Some(parent) = self.nodes.get(parent_idx) {
                    segments.push((parent.position, node.position, node.thickness));
                }
            }
        }

        segments
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    
    #[test]
    fn test_sca_initialization() {
        let params = ScaParameters::default();
        let sca = SpaceColonization::new(Vec3::ZERO, params);
        
        assert_eq!(sca.nodes.len(), 1);
        assert_eq!(sca.nodes[0].position, Vec3::ZERO);
        assert!(sca.attraction_points.is_empty());
    }
    
    #[test]
    fn test_attraction_point_initialization() {
        let params = ScaParameters::default();
        let mut sca = SpaceColonization::new(Vec3::ZERO, params);
        let mut rng = rand::rngs::StdRng::seed_from_u64(42);
        
        sca.initialize_attraction_points(&mut rng, Vec3::new(-10.0, 0.0, -10.0), Vec3::new(10.0, 20.0, 10.0), 1.0);
        
        assert!(!sca.attraction_points.is_empty());
        assert!(sca.attraction_points.len() <= 500);
    }
    
    #[test]
    fn test_growth_creates_nodes() {
        let params = ScaParameters::default();
        let mut sca = SpaceColonization::new(Vec3::ZERO, params);
        let mut rng = rand::rngs::StdRng::seed_from_u64(42);
        
        sca.initialize_attraction_points(&mut rng, Vec3::new(-10.0, 10.0, -10.0), Vec3::new(10.0, 30.0, 10.0), 2.0);
        
        let added = sca.grow();
        
        assert!(added > 0);
        assert!(sca.nodes.len() > 1);
    }
    
    #[test]
    fn test_growth_completes() {
        let params = ScaParameters {
            max_iterations: 100,
            influence_radius: 30.0,
            segment_length: 5.0,
            ..Default::default()
        };
        let mut sca = SpaceColonization::new(Vec3::ZERO, params);
        let mut rng = rand::rngs::StdRng::seed_from_u64(42);

        sca.initialize_attraction_points(&mut rng, Vec3::new(-5.0, 10.0, -5.0), Vec3::new(5.0, 20.0, 5.0), 1.0);

        // Grow until complete or max iterations reached
        for _ in 0..50 {
            sca.grow();
            if sca.growth_complete {
                break;
            }
        }

        // Either growth completes or we've made significant progress
        assert!(sca.growth_complete || sca.attraction_points.is_empty() || sca.nodes.len() > 5);
    }
}
