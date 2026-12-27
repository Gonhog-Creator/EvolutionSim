//! Space Colonization Algorithm for procedural plant growth
//!
//! This module implements the Space Colonization Algorithm (SCA) for generating
//! realistic plant structures that adapt to their environment. The algorithm
//! simulates branch competition for space, producing natural-looking growth patterns.
//!
//! Performance optimizations:
//! - Uniform grid spatial partitioning for attraction point queries
//! - Incremental growth (few segments per tick)
//! - Configurable attraction point density
//!
//! Based on: Runions, A., Lane, B., & Prusinkiewicz, P. (2007). Modeling trees with a space colonization algorithm.

use bevy::math::Vec3;
use rand::RngExt;
use std::collections::{HashMap, HashSet};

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

/// Uniform grid over node positions for closest-node queries.
/// Cell size equals the influence radius, so each query inspects at most a
/// 3x3x3 cell neighborhood.
struct NodeGrid {
    cell_size: f32,
    cells: HashMap<(i32, i32, i32), Vec<usize>>,
}

impl NodeGrid {
    fn build(nodes: &[BranchNode], influence_radius: f32) -> Self {
        let cell_size = influence_radius.max(1e-3);
        let mut cells: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
        for (idx, node) in nodes.iter().enumerate() {
            cells
                .entry(Self::cell_of(node.position, cell_size))
                .or_default()
                .push(idx);
        }
        Self { cell_size, cells }
    }

    fn cell_of(position: Vec3, cell_size: f32) -> (i32, i32, i32) {
        (
            (position.x / cell_size).floor() as i32,
            (position.y / cell_size).floor() as i32,
            (position.z / cell_size).floor() as i32,
        )
    }

    /// Closest node index within `influence_radius`, matching the brute-force
    /// scan: the lowest node index wins distance ties.
    fn closest_node(
        &self,
        position: Vec3,
        nodes: &[BranchNode],
        influence_radius: f32,
    ) -> Option<usize> {
        let (cx, cy, cz) = Self::cell_of(position, self.cell_size);
        let reach = (influence_radius / self.cell_size).ceil() as i32;
        let mut best: Option<(f32, usize)> = None;
        for dx in -reach..=reach {
            for dy in -reach..=reach {
                for dz in -reach..=reach {
                    if let Some(indices) = self.cells.get(&(cx + dx, cy + dy, cz + dz)) {
                        for &idx in indices {
                            let dist = nodes[idx].position.distance(position);
                            if dist >= influence_radius {
                                continue;
                            }
                            let better = match best {
                                None => true,
                                Some((best_dist, best_idx)) => {
                                    dist < best_dist || (dist == best_dist && idx < best_idx)
                                }
                            };
                            if better {
                                best = Some((dist, idx));
                            }
                        }
                    }
                }
            }
        }
        best.map(|(_, idx)| idx)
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
    pub fn initialize_attraction_points(
        &mut self,
        rng: &mut impl RngExt,
        min: Vec3,
        max: Vec3,
        density: f32,
    ) {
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
        let grid = NodeGrid::build(&self.nodes, self.parameters.influence_radius);
        for (point_idx, point) in self.attraction_points.iter_mut().enumerate() {
            point.associated_node = grid.closest_node(
                point.position,
                &self.nodes,
                self.parameters.influence_radius,
            );

            // Mark points within kill radius for removal
            if let Some(node_idx) = point.associated_node
                && self.nodes[node_idx].position.distance(point.position)
                    < self.parameters.kill_radius
            {
                points_to_remove.insert(point_idx);
            }
        }

        // Step 2: For each node with associated points, calculate average direction
        let mut node_directions: Vec<Option<Vec3>> = vec![None; self.nodes.len()];
        let mut node_point_counts: Vec<usize> = vec![0; self.nodes.len()];

        for (point_idx, point) in self.attraction_points.iter().enumerate() {
            if let Some(node_idx) = point.associated_node
                && !points_to_remove.contains(&point_idx)
            {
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

        // Step 3: Create new nodes in the calculated directions. A branch that
        // cannot get closer to its points would grow the same twig again on every
        // round and never finish, so a twig that is there already is left out.
        let twig = |parent: usize, at: Vec3| (parent, at.to_array().map(f32::to_bits));
        let there: HashSet<_> = self
            .nodes
            .iter()
            .filter_map(|node| Some(twig(node.parent?, node.position)))
            .collect();
        for (node_idx, direction) in node_directions.iter().enumerate() {
            if let Some(dir) = direction
                && node_point_counts[node_idx] > 0
            {
                let parent = &self.nodes[node_idx];
                let new_position = parent.position + dir * self.parameters.segment_length;
                if there.contains(&twig(node_idx, new_position)) {
                    continue;
                }

                // Decrease thickness with distance from root
                let thickness = parent.thickness * 0.95;

                new_nodes.push(BranchNode {
                    position: new_position,
                    parent: Some(node_idx),
                    thickness: thickness.max(0.5),
                });
            }
        }

        // Step 4: Remove points that were too close to nodes
        let points_to_keep: Vec<usize> = self
            .attraction_points
            .iter()
            .enumerate()
            .filter(|(idx, _)| !points_to_remove.contains(idx))
            .map(|(idx, _)| idx)
            .collect();
        self.attraction_points = points_to_keep
            .into_iter()
            .map(|idx| self.attraction_points[idx].clone())
            .collect();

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
            if let Some(parent_idx) = node.parent
                && let Some(parent) = self.nodes.get(parent_idx)
            {
                segments.push((parent.position, node.position, node.thickness));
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

        sca.initialize_attraction_points(
            &mut rng,
            Vec3::new(-10.0, 0.0, -10.0),
            Vec3::new(10.0, 20.0, 10.0),
            1.0,
        );

        assert!(!sca.attraction_points.is_empty());
        assert!(sca.attraction_points.len() <= 500);
    }

    #[test]
    fn a_branch_that_cannot_reach_its_point_stops() {
        let params = ScaParameters {
            influence_radius: 70.0,
            segment_length: 18.0,
            kill_radius: 2.0,
            ..ScaParameters::default()
        };
        let mut sca = SpaceColonization::new(Vec3::ZERO, params);
        // Every twig oversteps this point, and the root stays closest to it.
        sca.attraction_points.push(AttractionPoint {
            position: Vec3::new(5.0, 0.0, 0.0),
            associated_node: None,
        });
        assert_eq!(sca.grow(), 1);
        assert!(sca.growth_complete);
    }

    #[test]
    fn test_growth_creates_nodes() {
        let params = ScaParameters::default();
        let mut sca = SpaceColonization::new(Vec3::ZERO, params);
        let mut rng = rand::rngs::StdRng::seed_from_u64(42);

        sca.initialize_attraction_points(
            &mut rng,
            Vec3::new(-10.0, 10.0, -10.0),
            Vec3::new(10.0, 30.0, 10.0),
            2.0,
        );

        let added = sca.grow();

        assert!(added > 0);
        assert!(sca.nodes.len() > 1);
    }

    #[test]
    fn test_grid_association_matches_brute_force() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let mut nodes = Vec::new();
        for i in 0..60 {
            nodes.push(BranchNode {
                position: Vec3::new(
                    rng.random::<f32>() * 100.0 - 50.0,
                    rng.random::<f32>() * 100.0 - 50.0,
                    rng.random::<f32>() * 100.0 - 50.0,
                ),
                parent: if i == 0 { None } else { Some(i - 1) },
                thickness: 1.0,
            });
        }

        let influence_radius = 25.0;
        let grid = NodeGrid::build(&nodes, influence_radius);
        for _ in 0..200 {
            let point = Vec3::new(
                rng.random::<f32>() * 120.0 - 60.0,
                rng.random::<f32>() * 120.0 - 60.0,
                rng.random::<f32>() * 120.0 - 60.0,
            );
            let mut expected = None;
            let mut best_dist = f32::MAX;
            for (idx, node) in nodes.iter().enumerate() {
                let dist = node.position.distance(point);
                if dist < best_dist && dist < influence_radius {
                    best_dist = dist;
                    expected = Some(idx);
                }
            }
            assert_eq!(
                grid.closest_node(point, &nodes, influence_radius),
                expected,
                "grid query diverged from brute force at {point:?}"
            );
        }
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

        sca.initialize_attraction_points(
            &mut rng,
            Vec3::new(-5.0, 10.0, -5.0),
            Vec3::new(5.0, 20.0, 5.0),
            1.0,
        );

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
