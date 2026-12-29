//! Full NEAT (NeuroEvolution of Augmenting Topologies) framework — Level 3
//! (Simple NEAT) of the neural complexity roadmap. Independent of
//! `neural::Brain` (the fixed Level 1/2 MLP). This is feedforward-only for now
//! (see the module-level design notes below).
//!
//! A Level 1/2 fixed-brain creature may "graduate" a child to a `NeatGenome`
//! at reproduction with a small, memory-scaled probability (see
//! `neat_graduation_chance` in `sim.rs`) once `BrainLevelUnlock` allows Level
//! 3 — the child's initial genome is built by `NeatGenome::from_brain_pruned`,
//! a sparsified approximation of the parent's fixed brain so behavior carries
//! over instead of restarting from scratch. See `sim::reproduction_system` for
//! the integration point.
//!
//! Design decisions (recap from planning discussion):
//! - No explicit fitness function or generational selection: mutation happens
//!   at reproduction, natural selection (survival/reproduction) does the
//!   pruning. Crossover and speciation are deliberately out of scope for this
//!   phase — a NEAT-brained creature always reproduces asexually (mutation
//!   only), even if it has a mate.
//! - Topology stays strictly feedforward (acyclic). Recurrence/memory comes
//!   from reusing `Activation::Latch` on hidden nodes (a leaky integrator),
//!   not from cyclic connections. True recurrent connections are a documented
//!   possible future upgrade, not built here.
//! - Node IDs are global and allocated from a single shared `InnovationTracker`
//!   (not just a local Vec index) so that structurally-identical mutations in
//!   different genomes can, in principle, be recognized as "the same" gene —
//!   this is what crossover (a future phase) will need for innovation-number
//!   alignment.
//! - The innovation/node-id dedup cache is windowed (`clear_recent_window`),
//!   not permanent, to keep memory bounded in a simulation that runs
//!   continuously rather than in discrete generations. Nothing currently
//!   calls `clear_recent_window` periodically — a future cleanup pass.

use bevy::prelude::Resource;
use rand::RngExt;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

use crate::neural::{Activation, Brain, N_INPUTS, N_OUTPUTS, gaussian_f32};

pub type NodeId = u32;

/// Runtime unlock flags for the brain evolution levels. Central source of
/// truth for which levels are currently available to the population; the
/// canonical definitions live in `neural::BrainLevel`.
///
/// - `variable_fixed`: Level 2 (size classes) — default on.
/// - `simple_neat`: Level 3 (Simple NEAT) — default on.
/// - `topology_neat`: Level 4 (Topology NEAT) — default off.
/// - `recurrent_neat`: Level 5 (Recurrent NEAT) — default off.
#[derive(Resource, Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct BrainLevelUnlock {
    pub variable_fixed: bool,
    pub simple_neat: bool,
    pub topology_neat: bool,
    pub recurrent_neat: bool,
}

impl BrainLevelUnlock {
    /// Default progression: Levels 2-5 are available from the start. Level 5
    /// (Recurrent NEAT) went live with the `ConnectionGene::recurrent`
    /// previous-tick delay-line edges.
    pub fn default_progression() -> Self {
        Self {
            variable_fixed: true,
            simple_neat: true,
            topology_neat: true,
            recurrent_neat: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    Input,
    /// Always outputs 1.0. Standard NEAT trick: per-node bias is just an
    /// evolvable connection weight from this node, instead of a separate
    /// bias field on every `NodeGene`.
    Bias,
    Output,
    Hidden,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NodeGene {
    pub id: NodeId,
    pub kind: NodeKind,
    /// Ignored for `Output` nodes (always evaluated with `Activation::Tanh`
    /// for output stability, matching `neural::Brain`'s convention).
    pub activation: Activation,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConnectionGene {
    pub in_node: NodeId,
    pub out_node: NodeId,
    pub weight: f32,
    pub enabled: bool,
    pub innovation: u64,
    /// Recurrent connection (Brain Level 5): reads the source node's value
    /// from the *previous* forward pass instead of the current one. This is
    /// the standard rtNEAT trick that lets cyclic topologies evaluate in a
    /// single acyclic pass — the recurrent edge is a one-tick delay line.
    /// Only ever created when `BrainLevelUnlock::recurrent_neat` is on.
    #[serde(default)]
    pub recurrent: bool,
    /// Hebbian learning rate for this synapse (lifetime learning, Level 5).
    /// 0 = static weight; positive = Hebbian (fire-together-wire-together);
    /// negative = anti-Hebbian (decorrelates pre/post). The learned component
    /// lives in `NeatGenome::weight_delta` and resets at birth, so offspring
    /// inherit the baseline genome, not the parent's learned state.
    #[serde(default)]
    pub plasticity: f32,
}

/// Maximum enabled recurrent connections per genome — the Level-5 stability
/// cap. Bounded by the previous-tick delay semantics so oscillation stays
/// damped, and small enough that recurrent wiring can't dominate a brain.
pub const MAX_RECURRENT_CONNECTIONS: usize = 8;

/// Global, shared allocator for node IDs and connection innovation numbers.
/// A single `Resource` shared by the whole population. Serialized into saves
/// so loaded genomes never collide with freshly allocated IDs/innovations.
#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
pub struct InnovationTracker {
    next_node_id: NodeId,
    next_innovation: u64,
    /// Dedup cache: two genomes independently adding the same (in, out) edge
    /// within the current window get the same innovation number.
    #[serde(default)]
    recent_connections: HashMap<(NodeId, NodeId), u64>,
    /// Dedup cache: two genomes independently splitting the same connection
    /// (identified by its innovation number) within the current window
    /// create the same new node ID.
    #[serde(default)]
    recent_splits: HashMap<u64, NodeId>,
}

impl Default for InnovationTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl InnovationTracker {
    pub fn new() -> Self {
        Self {
            next_node_id: 0,
            next_innovation: 0,
            recent_connections: HashMap::new(),
            recent_splits: HashMap::new(),
        }
    }

    pub fn alloc_node_id(&mut self) -> NodeId {
        let id = self.next_node_id;
        self.next_node_id += 1;
        id
    }

    /// Innovation number for an (in_node, out_node) connection. Returns the
    /// same number for the same pair if requested again before the window is
    /// cleared, so independently-evolved identical mutations stay alignable.
    pub fn connection_innovation(&mut self, in_node: NodeId, out_node: NodeId) -> u64 {
        if let Some(&inn) = self.recent_connections.get(&(in_node, out_node)) {
            return inn;
        }
        let inn = self.next_innovation;
        self.next_innovation += 1;
        self.recent_connections.insert((in_node, out_node), inn);
        inn
    }

    /// Node ID created by splitting the connection with the given innovation
    /// number. Returns the same ID for repeated splits of that same
    /// connection before the window is cleared.
    pub fn split_node_id(&mut self, connection_innovation: u64) -> NodeId {
        if let Some(&id) = self.recent_splits.get(&connection_innovation) {
            return id;
        }
        let id = self.alloc_node_id();
        self.recent_splits.insert(connection_innovation, id);
        id
    }

    /// Clear the dedup caches. Called periodically by the speciation system
    /// to keep memory bounded — does not affect already-assigned
    /// IDs/innovation numbers, only whether *future* identical mutations get
    /// deduplicated against *past* ones.
    pub fn clear_recent_window(&mut self) {
        self.recent_connections.clear();
        self.recent_splits.clear();
    }
}

/// Precomputed incoming edge for a destination node. Stored as a cache
/// (invalidated with the topological order) so the forward pass can sum
/// contributions without scanning all connections or doing HashMap lookups.
#[derive(Clone, Debug)]
struct IncomingEdge {
    src_idx: usize,
    conn_idx: usize,
}

/// A single evolvable NEAT brain with optional one-tick recurrent edges.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NeatGenome {
    nodes: Vec<NodeGene>,
    id_to_index: HashMap<NodeId, usize>,
    connections: Vec<ConnectionGene>,
    /// Per-node persisted state, parallel to `nodes` (only meaningful for
    /// nodes using `Activation::Latch`).
    node_state: Vec<f32>,
    /// The order and both incoming edge lists form a single derived cache.
    /// Ignore any order saved by earlier versions so the first evaluation
    /// rebuilds all three together, even when it comes from the inspector.
    #[serde(skip)]
    topo_cache: Option<Vec<usize>>,
    /// Per-destination-node incoming edges, parallel to `nodes`. Rebuilt
    /// together with `topo_cache` so forward passes are O(connections).
    #[serde(skip)]
    incoming_edges: Vec<Vec<IncomingEdge>>,
    /// Per-destination-node incoming *recurrent* edges — these read
    /// `values_prev` (the previous tick's outputs) rather than the current
    /// pass's values, so they may close cycles without breaking topo order.
    #[serde(skip)]
    incoming_recurrent: Vec<Vec<IncomingEdge>>,
    /// Reusable scratch buffer for node values during the forward pass.
    /// Avoids allocating a fresh Vec every tick for every creature.
    #[serde(skip)]
    values_scratch: Vec<f32>,
    /// Node values from the previous forward pass — the read side of every
    /// recurrent edge. Serialized so recurrent memory survives save/load
    /// (same rationale as `node_state`).
    #[serde(default)]
    values_prev: Vec<f32>,
    /// Hebbian-learned weight offsets, parallel to `connections`. Effective
    /// weight = `weight + weight_delta[i]`; the delta accumulates during
    /// lifetime via `plasticity` and is cleared by `reset_state` at birth —
    /// learned knowledge is NOT inherited.
    #[serde(default)]
    weight_delta: Vec<f32>,
    n_inputs: usize,
    /// Indices into `nodes` of the output nodes, in output order. Needed
    /// because output nodes aren't always at a fixed position range (e.g.
    /// `from_brain_pruned` places hidden nodes before outputs).
    output_indices: Vec<usize>,
}

impl NeatGenome {
    /// Build a minimal starting genome: `n_inputs` input nodes, one bias
    /// node, `n_outputs` output nodes, fully connected input+bias -> output
    /// with small random weights, no hidden nodes.
    #[allow(dead_code)]
    pub fn new_minimal(
        n_inputs: usize,
        n_outputs: usize,
        tracker: &mut InnovationTracker,
        rng: &mut impl RngExt,
    ) -> Self {
        let mut nodes = Vec::with_capacity(n_inputs + 1 + n_outputs);
        let mut id_to_index = HashMap::new();

        for _ in 0..n_inputs {
            let id = tracker.alloc_node_id();
            id_to_index.insert(id, nodes.len());
            nodes.push(NodeGene {
                id,
                kind: NodeKind::Input,
                activation: Activation::Linear,
            });
        }
        let bias_id = tracker.alloc_node_id();
        id_to_index.insert(bias_id, nodes.len());
        nodes.push(NodeGene {
            id: bias_id,
            kind: NodeKind::Bias,
            activation: Activation::Linear,
        });

        let mut output_ids = Vec::with_capacity(n_outputs);
        for _ in 0..n_outputs {
            let id = tracker.alloc_node_id();
            id_to_index.insert(id, nodes.len());
            output_ids.push(id);
            nodes.push(NodeGene {
                id,
                kind: NodeKind::Output,
                activation: Activation::Tanh,
            });
        }

        let source_ids: Vec<NodeId> = nodes
            .iter()
            .filter(|n| n.kind != NodeKind::Output)
            .map(|n| n.id)
            .collect();

        let mut connections = Vec::with_capacity(source_ids.len() * output_ids.len());
        for &out_id in &output_ids {
            for &in_id in &source_ids {
                let innovation = tracker.connection_innovation(in_id, out_id);
                connections.push(ConnectionGene {
                    in_node: in_id,
                    out_node: out_id,
                    weight: rng.random_range(-1.0..1.0_f32),
                    enabled: true,
                    innovation,
                    recurrent: false,
                    plasticity: 0.0,
                });
            }
        }

        let node_state = vec![0.0; nodes.len()];
        let values_prev = vec![0.0; nodes.len()];
        let output_indices = output_ids.iter().map(|id| id_to_index[id]).collect();
        Self {
            nodes,
            id_to_index,
            connections,
            node_state,
            topo_cache: None,
            incoming_edges: Vec::new(),
            incoming_recurrent: Vec::new(),
            values_scratch: Vec::new(),
            values_prev,
            weight_delta: Vec::new(),
            n_inputs,
            output_indices,
        }
    }

    /// Build a NeatGenome that approximates a `Fixed` brain's behavior: same
    /// input/hidden/hidden/output layout and per-neuron activations, but
    /// only the `max_incoming` strongest incoming weights are kept per
    /// neuron (plus its bias connection) instead of every dense connection.
    /// Used when a creature "graduates" from `neural::Brain` to full NEAT —
    /// the child starts behaviorally similar to its parent (not identical,
    /// since weak connections are dropped) rather than from scratch, then
    /// evolves topology from there via ordinary mutation.
    pub fn from_brain_pruned(
        brain: &Brain,
        max_incoming: usize,
        tracker: &mut InnovationTracker,
    ) -> Self {
        use crate::neural::{MAX_H1, MAX_H2, N_INPUTS, N_OUTPUTS};

        let h1_count = brain.size.h1_count();
        let h2_count = brain.size.h2_count();

        let mut nodes = Vec::with_capacity(N_INPUTS + 1 + h1_count + h2_count + N_OUTPUTS);
        let mut id_to_index = HashMap::new();

        let mut input_ids = Vec::with_capacity(N_INPUTS);
        for _ in 0..N_INPUTS {
            let id = tracker.alloc_node_id();
            id_to_index.insert(id, nodes.len());
            input_ids.push(id);
            nodes.push(NodeGene {
                id,
                kind: NodeKind::Input,
                activation: Activation::Linear,
            });
        }
        let bias_id = tracker.alloc_node_id();
        id_to_index.insert(bias_id, nodes.len());
        nodes.push(NodeGene {
            id: bias_id,
            kind: NodeKind::Bias,
            activation: Activation::Linear,
        });

        let mut h1_ids = Vec::with_capacity(h1_count);
        for &activation in &brain.act_h1[..h1_count] {
            let id = tracker.alloc_node_id();
            id_to_index.insert(id, nodes.len());
            h1_ids.push(id);
            nodes.push(NodeGene {
                id,
                kind: NodeKind::Hidden,
                activation,
            });
        }
        let mut h2_ids = Vec::with_capacity(h2_count);
        for &activation in &brain.act_h2[..h2_count] {
            let id = tracker.alloc_node_id();
            id_to_index.insert(id, nodes.len());
            h2_ids.push(id);
            nodes.push(NodeGene {
                id,
                kind: NodeKind::Hidden,
                activation,
            });
        }
        let mut output_ids = Vec::with_capacity(N_OUTPUTS);
        for _ in 0..N_OUTPUTS {
            let id = tracker.alloc_node_id();
            id_to_index.insert(id, nodes.len());
            output_ids.push(id);
            nodes.push(NodeGene {
                id,
                kind: NodeKind::Output,
                activation: Activation::Tanh,
            });
        }

        let mut connections = Vec::new();

        // H1 <- inputs (pruned) + bias (always kept).
        for (i, &h1_id) in h1_ids.iter().enumerate() {
            let mut sources: Vec<(NodeId, f32)> = input_ids
                .iter()
                .enumerate()
                .map(|(j, &in_id)| (in_id, brain.w1()[i * N_INPUTS + j]))
                .collect();
            prune_and_push(&mut connections, tracker, &mut sources, max_incoming, h1_id);
            push_bias_connection(&mut connections, tracker, bias_id, h1_id, brain.b1()[i]);
        }
        // H2 <- H1 (pruned) + bias. w2 is stored with max-size stride MAX_H1.
        for (i, &h2_id) in h2_ids.iter().enumerate() {
            let mut sources: Vec<(NodeId, f32)> = h1_ids
                .iter()
                .enumerate()
                .map(|(j, &h1_id)| (h1_id, brain.w2()[i * MAX_H1 + j]))
                .collect();
            prune_and_push(&mut connections, tracker, &mut sources, max_incoming, h2_id);
            push_bias_connection(&mut connections, tracker, bias_id, h2_id, brain.b2()[i]);
        }
        // Outputs <- H2 (pruned) + bias. w3 is stored with max-size stride MAX_H2.
        for (i, &out_id) in output_ids.iter().enumerate() {
            let mut sources: Vec<(NodeId, f32)> = h2_ids
                .iter()
                .enumerate()
                .map(|(j, &h2_id)| (h2_id, brain.w3()[i * MAX_H2 + j]))
                .collect();
            prune_and_push(
                &mut connections,
                tracker,
                &mut sources,
                max_incoming,
                out_id,
            );
            push_bias_connection(&mut connections, tracker, bias_id, out_id, brain.b3()[i]);
        }

        let node_state = vec![0.0; nodes.len()];
        let values_prev = vec![0.0; nodes.len()];
        let output_indices = output_ids.iter().map(|id| id_to_index[id]).collect();
        Self {
            nodes,
            id_to_index,
            connections,
            node_state,
            topo_cache: None,
            incoming_edges: Vec::new(),
            incoming_recurrent: Vec::new(),
            values_scratch: Vec::new(),
            values_prev,
            weight_delta: Vec::new(),
            n_inputs: N_INPUTS,
            output_indices,
        }
    }

    #[allow(dead_code)] // public API for future visualization / tests
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
    #[allow(dead_code)] // public API for future visualization / tests
    pub fn hidden_node_count(&self) -> usize {
        self.nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Hidden)
            .count()
    }
    #[allow(dead_code)] // public API for future visualization / tests
    pub fn connection_count(&self) -> usize {
        self.connections.len()
    }
    #[allow(dead_code)] // public API for future visualization / tests
    pub fn enabled_connection_count(&self) -> usize {
        self.connections.iter().filter(|c| c.enabled).count()
    }
    /// Number of hidden nodes that use the `Activation::Latch` leaky integrator.
    pub fn latch_node_count(&self) -> usize {
        self.nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Hidden && n.activation == Activation::Latch)
            .count()
    }
    /// Single-pass `(hidden_nodes, enabled_connections, latch_hidden_nodes)`
    /// used by the metabolism system to charge a NEAT brain for its size and
    /// its memory, without iterating the node/connection lists three times.
    pub fn metabolic_stats(&self) -> (usize, usize, usize) {
        let mut hidden = 0;
        let mut latch = 0;
        for n in &self.nodes {
            if n.kind == NodeKind::Hidden {
                hidden += 1;
                if n.activation == Activation::Latch {
                    latch += 1;
                }
            }
        }
        let enabled = self.connections.iter().filter(|c| c.enabled).count();
        (hidden, enabled, latch)
    }
    #[allow(dead_code)] // public API for future visualization / tests
    pub fn nodes(&self) -> &[NodeGene] {
        &self.nodes
    }
    #[allow(dead_code)] // public API for future visualization / tests
    pub fn connections(&self) -> &[ConnectionGene] {
        &self.connections
    }

    /// Index of a node in the `nodes` array by its global `NodeId`. Used by
    /// the visualizer to map connection endpoints to screen positions.
    #[allow(dead_code)] // public API for future visualization / tests
    pub fn index_of(&self, id: NodeId) -> Option<usize> {
        self.id_to_index.get(&id).copied()
    }

    /// Forward pass. `&mut self` because `Activation::Latch` nodes persist
    /// state across calls (same rationale as `neural::Brain::forward`), and
    /// because recurrent edges snapshot this pass's outputs into
    /// `values_prev` for the next tick.
    pub fn forward(&mut self, inputs: &[f32; N_INPUTS]) -> [f32; N_OUTPUTS] {
        debug_assert_eq!(self.n_inputs, N_INPUTS, "NeatGenome input length mismatch");
        self.ensure_topo_order();
        // Destructure to borrow fields disjointly — avoids a topo-order clone.
        let Self {
            topo_cache,
            nodes,
            connections,
            incoming_edges,
            incoming_recurrent,
            node_state,
            values_prev,
            weight_delta,
            values_scratch,
            output_indices,
            ..
        } = self;
        let order = topo_cache.as_deref().unwrap_or(&[]);
        values_scratch.resize(nodes.len(), 0.0);
        values_prev.resize(nodes.len(), 0.0);
        weight_delta.resize(connections.len(), 0.0);
        Self::compute_values_into(
            nodes,
            connections,
            incoming_edges,
            incoming_recurrent,
            order,
            inputs,
            node_state,
            values_prev,
            weight_delta,
            values_scratch,
        );
        // Hebbian learning: plastic synapses drift by pre·post correlation.
        Self::apply_hebbian(
            connections,
            incoming_edges,
            incoming_recurrent,
            values_scratch,
            values_prev,
            weight_delta,
        );
        // Recurrent edges read this snapshot on the next tick.
        values_prev.copy_from_slice(values_scratch);
        let mut outputs = [0.0f32; N_OUTPUTS];
        for (i, &idx) in output_indices.iter().enumerate() {
            outputs[i] = values_scratch[idx];
        }
        outputs
    }

    /// Side-effect-free preview forward pass: returns every node's value, but
    /// runs on a scratch copy of the latch state so the creature's real memory
    /// is not advanced by the UI inspector. Recurrent edges read the creature's
    /// live `values_prev` (read-only — the preview does not update it).
    pub fn forward_with_activations(&mut self, inputs: &[f32]) -> Vec<f32> {
        debug_assert_eq!(
            inputs.len(),
            self.n_inputs,
            "NeatGenome input length mismatch"
        );
        self.ensure_topo_order();
        let order = self.topo_cache.as_deref().unwrap_or(&[]).to_vec();
        let mut scratch = self.node_state.clone();
        if self.values_prev.len() != self.nodes.len() {
            self.values_prev.resize(self.nodes.len(), 0.0);
        }
        Self::compute_values(
            &self.nodes,
            &self.connections,
            &self.incoming_edges,
            &self.incoming_recurrent,
            &order,
            inputs,
            &mut scratch,
            &self.values_prev,
            &self.weight_delta,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn compute_values(
        nodes: &[NodeGene],
        connections: &[ConnectionGene],
        incoming_edges: &[Vec<IncomingEdge>],
        incoming_recurrent: &[Vec<IncomingEdge>],
        order: &[usize],
        inputs: &[f32],
        node_state: &mut [f32],
        values_prev: &[f32],
        weight_delta: &[f32],
    ) -> Vec<f32> {
        let mut values = vec![0.0f32; nodes.len()];
        Self::compute_values_into(
            nodes,
            connections,
            incoming_edges,
            incoming_recurrent,
            order,
            inputs,
            node_state,
            values_prev,
            weight_delta,
            &mut values,
        );
        values
    }

    #[allow(clippy::too_many_arguments)]
    fn compute_values_into(
        nodes: &[NodeGene],
        connections: &[ConnectionGene],
        incoming_edges: &[Vec<IncomingEdge>],
        incoming_recurrent: &[Vec<IncomingEdge>],
        order: &[usize],
        inputs: &[f32],
        node_state: &mut [f32],
        values_prev: &[f32],
        weight_delta: &[f32],
        values: &mut [f32],
    ) {
        for &idx in order {
            let (kind, activation) = {
                let node = &nodes[idx];
                (node.kind, node.activation)
            };
            match kind {
                NodeKind::Input => {
                    // Input nodes are always nodes[0..n_inputs] in construction
                    // order and are never reordered or removed.
                    values[idx] = inputs[idx];
                }
                NodeKind::Bias => {
                    values[idx] = 1.0;
                }
                NodeKind::Hidden | NodeKind::Output => {
                    let mut sum = 0.0f32;
                    for edge in &incoming_edges[idx] {
                        let conn = &connections[edge.conn_idx];
                        let w =
                            conn.weight + weight_delta.get(edge.conn_idx).copied().unwrap_or(0.0);
                        sum += w * values[edge.src_idx];
                    }
                    // Recurrent inputs read the previous tick's node values —
                    // a one-tick delay line that makes cyclic graphs evaluable.
                    for edge in &incoming_recurrent[idx] {
                        let conn = &connections[edge.conn_idx];
                        let w =
                            conn.weight + weight_delta.get(edge.conn_idx).copied().unwrap_or(0.0);
                        sum += w * values_prev.get(edge.src_idx).copied().unwrap_or(0.0);
                    }
                    let act = if kind == NodeKind::Output {
                        Activation::Tanh
                    } else {
                        activation
                    };
                    values[idx] = act.apply(sum, &mut node_state[idx]);
                }
            }
        }
    }

    /// One Hebbian update step over every enabled connection: plastic
    /// synapses accumulate `plasticity * pre * post` into `weight_delta`,
    /// clamped so learned offsets stay bounded. `pre` is the source node's
    /// current value (feedforward) or previous-tick value (recurrent);
    /// `post` is the destination's current value.
    fn apply_hebbian(
        connections: &[ConnectionGene],
        incoming_edges: &[Vec<IncomingEdge>],
        incoming_recurrent: &[Vec<IncomingEdge>],
        values: &[f32],
        values_prev: &[f32],
        weight_delta: &mut [f32],
    ) {
        const MAX_LEARNED_DELTA: f32 = 1.5;
        for dst in 0..incoming_edges.len() {
            let post = values[dst];
            if post.abs() < 1e-6 {
                continue;
            }
            for edge in incoming_edges[dst]
                .iter()
                .chain(incoming_recurrent[dst].iter())
            {
                let conn = &connections[edge.conn_idx];
                if conn.plasticity == 0.0 {
                    continue;
                }
                let pre = if conn.recurrent {
                    values_prev.get(edge.src_idx).copied().unwrap_or(0.0)
                } else {
                    values[edge.src_idx]
                };
                let d = &mut weight_delta[edge.conn_idx];
                *d = (*d + conn.plasticity * pre * post)
                    .clamp(-MAX_LEARNED_DELTA, MAX_LEARNED_DELTA);
            }
        }
    }

    /// Clear all `Latch` node memory, the recurrent-edge delay buffer, and
    /// any Hebbian-learned weight offsets. Call at birth, mirroring
    /// `neural::Brain::reset_latch_state` — offspring inherit the baseline
    /// genome, not the parent's learned synaptic state.
    pub fn reset_state(&mut self) {
        self.node_state.iter_mut().for_each(|s| *s = 0.0);
        self.values_prev.iter_mut().for_each(|v| *v = 0.0);
        self.weight_delta.iter_mut().for_each(|d| *d = 0.0);
    }

    fn ensure_topo_order(&mut self) {
        if self.topo_cache.is_none() {
            self.topo_cache = Some(self.compute_topo_order());
            self.rebuild_incoming_edges();
        }
    }

    fn rebuild_incoming_edges(&mut self) {
        let n = self.nodes.len();
        self.incoming_edges = vec![Vec::new(); n];
        self.incoming_recurrent = vec![Vec::new(); n];
        for (ci, c) in self.connections.iter().enumerate() {
            if !c.enabled {
                continue;
            }
            if let (Some(&src_idx), Some(&dst_idx)) = (
                self.id_to_index.get(&c.in_node),
                self.id_to_index.get(&c.out_node),
            ) {
                let edge = IncomingEdge {
                    src_idx,
                    conn_idx: ci,
                };
                if c.recurrent {
                    self.incoming_recurrent[dst_idx].push(edge);
                } else {
                    self.incoming_edges[dst_idx].push(edge);
                }
            }
        }
    }

    /// Topological order over the *feedforward* edges only. Recurrent edges
    /// are excluded from the sort — they read `values_prev` (last tick), so
    /// they can close cycles safely and never affect evaluation order.
    fn compute_topo_order(&self) -> Vec<usize> {
        let n = self.nodes.len();
        let mut in_degree = vec![0usize; n];
        for c in self
            .connections
            .iter()
            .filter(|c| c.enabled && !c.recurrent)
        {
            if let Some(&to_idx) = self.id_to_index.get(&c.out_node) {
                in_degree[to_idx] += 1;
            }
        }
        let mut queue: VecDeque<usize> = (0..n).filter(|&i| in_degree[i] == 0).collect();
        let mut order = Vec::with_capacity(n);
        while let Some(idx) = queue.pop_front() {
            order.push(idx);
            let node_id = self.nodes[idx].id;
            for c in self
                .connections
                .iter()
                .filter(|c| c.enabled && !c.recurrent && c.in_node == node_id)
            {
                if let Some(&to_idx) = self.id_to_index.get(&c.out_node) {
                    in_degree[to_idx] -= 1;
                    if in_degree[to_idx] == 0 {
                        queue.push_back(to_idx);
                    }
                }
            }
        }
        assert_eq!(
            order.len(),
            n,
            "NeatGenome feedforward subgraph must stay acyclic (recurrent edges are excluded)"
        );
        order
    }
    /// Whether adding a *feedforward* edge `from -> to` would create a cycle,
    /// given the currently enabled feedforward connections. Recurrent edges
    /// are excluded — they read the previous tick's values and may close
    /// cycles without breaking evaluation order.
    fn would_create_cycle(&self, from_idx: usize, to_idx: usize) -> bool {
        if from_idx == to_idx {
            return true;
        }
        let mut visited = vec![false; self.nodes.len()];
        let mut stack = vec![to_idx];
        while let Some(cur) = stack.pop() {
            if cur == from_idx {
                return true;
            }
            if visited[cur] {
                continue;
            }
            visited[cur] = true;
            let cur_id = self.nodes[cur].id;
            for c in self
                .connections
                .iter()
                .filter(|c| c.enabled && !c.recurrent && c.in_node == cur_id)
            {
                if let Some(&nxt) = self.id_to_index.get(&c.out_node) {
                    stack.push(nxt);
                }
            }
        }
        false
    }

    /// Basic validity of a candidate edge (ignoring cycles): source is not an
    /// output, destination is not an input/bias, and the exact (in, out) pair
    /// is not already present.
    fn is_valid_pair(&self, from_idx: usize, to_idx: usize) -> bool {
        let from = &self.nodes[from_idx];
        let to = &self.nodes[to_idx];
        if from.kind == NodeKind::Output {
            return false;
        }
        if to.kind == NodeKind::Input || to.kind == NodeKind::Bias {
            return false;
        }
        let (from_id, to_id) = (from.id, to.id);
        !self
            .connections
            .iter()
            .any(|c| c.in_node == from_id && c.out_node == to_id)
    }

    /// Number of enabled recurrent connections — used to enforce
    /// `MAX_RECURRENT_CONNECTIONS` (the Level-5 stability cap).
    fn enabled_recurrent_count(&self) -> usize {
        self.connections
            .iter()
            .filter(|c| c.enabled && c.recurrent)
            .count()
    }

    /// Try to add a new random connection. Returns `false` if no valid
    /// candidate was found within a bounded number of attempts (e.g. the
    /// genome is already densely connected).
    ///
    /// When `allow_recurrent` is on (Brain Level 5), an edge that would
    /// create a cycle — including a self-loop — is added as *recurrent*: it
    /// reads the source node's previous-tick value, so the feedforward
    /// subgraph stays acyclic while the network gains memory/oscillation.
    /// Recurrent edges are capped at `MAX_RECURRENT_CONNECTIONS`.
    pub fn mutate_add_connection(
        &mut self,
        tracker: &mut InnovationTracker,
        rng: &mut impl RngExt,
        allow_recurrent: bool,
    ) -> bool {
        const MAX_ATTEMPTS: usize = 20;
        let n = self.nodes.len();
        if n < 2 {
            return false;
        }
        for _ in 0..MAX_ATTEMPTS {
            let from_idx = rng.random_range(0..n);
            let to_idx = rng.random_range(0..n);
            if !self.is_valid_pair(from_idx, to_idx) {
                continue;
            }
            let cyclic = from_idx == to_idx || self.would_create_cycle(from_idx, to_idx);
            let recurrent = if cyclic {
                if !allow_recurrent || self.enabled_recurrent_count() >= MAX_RECURRENT_CONNECTIONS {
                    continue;
                }
                true
            } else {
                false
            };
            let from_id = self.nodes[from_idx].id;
            let to_id = self.nodes[to_idx].id;
            let innovation = tracker.connection_innovation(from_id, to_id);
            self.connections.push(ConnectionGene {
                in_node: from_id,
                out_node: to_id,
                weight: rng.random_range(-1.0..1.0_f32),
                enabled: true,
                innovation,
                recurrent,
                // New synapses get a small random Hebbian rate when Level 5
                // is unlocked so plasticity is reachable without waiting for
                // pure mutation drift.
                plasticity: if allow_recurrent {
                    rng.random_range(-0.15..0.15_f32)
                } else {
                    0.0
                },
            });
            self.topo_cache = None;
            return true;
        }
        false
    }

    /// Split a random enabled connection into two, inserting a new hidden
    /// node in between (classic NEAT "add node" mutation). Returns `false`
    /// if there are no enabled connections to split.
    pub fn mutate_add_node(
        &mut self,
        tracker: &mut InnovationTracker,
        rng: &mut impl RngExt,
    ) -> bool {
        let enabled_indices: Vec<usize> = self
            .connections
            .iter()
            .enumerate()
            .filter(|(_, c)| c.enabled)
            .map(|(i, _)| i)
            .collect();
        if enabled_indices.is_empty() {
            return false;
        }
        let conn_idx = enabled_indices[rng.random_range(0..enabled_indices.len())];
        let (old_in, old_out, old_weight, old_innovation, old_recurrent) = {
            let c = &self.connections[conn_idx];
            (c.in_node, c.out_node, c.weight, c.innovation, c.recurrent)
        };
        self.connections[conn_idx].enabled = false;

        let new_id = tracker.split_node_id(old_innovation);
        // If the same connection is split twice in one genome (e.g. it was
        // re-enabled after a prior split), the cached node ID would collide.
        // Allocate a fresh ID instead so every node in this genome stays unique.
        let new_id = if self.id_to_index.contains_key(&new_id) {
            tracker.alloc_node_id()
        } else {
            new_id
        };
        let activation = Activation::ALL[rng.random_range(0..Activation::ALL.len())];
        let new_index = self.nodes.len();
        self.nodes.push(NodeGene {
            id: new_id,
            kind: NodeKind::Hidden,
            activation,
        });
        self.id_to_index.insert(new_id, new_index);
        self.node_state.push(0.0);

        let inn1 = tracker.connection_innovation(old_in, new_id);
        self.connections.push(ConnectionGene {
            in_node: old_in,
            out_node: new_id,
            weight: 1.0,
            enabled: true,
            innovation: inn1,
            recurrent: old_recurrent,
            plasticity: 0.0,
        });
        let inn2 = tracker.connection_innovation(new_id, old_out);
        self.connections.push(ConnectionGene {
            in_node: new_id,
            out_node: old_out,
            weight: old_weight,
            enabled: true,
            innovation: inn2,
            // One tick of delay stays one tick, and one recurrent edge stays
            // one. Nothing leads to the new node within a tick, so this cannot
            // close a loop.
            recurrent: false,
            plasticity: 0.0,
        });

        self.topo_cache = None;
        true
    }

    /// Perturb connection weights and plasticity rates with Gaussian noise
    /// (mirrors `neural::Brain::mutate`'s weight perturbation). Plasticity is
    /// clamped to ±0.5 — beyond that a synapse rewrites itself faster than
    /// the sensory stream can carry signal. `allow_plasticity` is the Level-5
    /// gate: when off, the plasticity gene stays at 0.
    pub fn mutate_weights(
        &mut self,
        rng: &mut impl RngExt,
        rate: f32,
        sigma: f32,
        allow_plasticity: bool,
    ) {
        for c in self.connections.iter_mut() {
            if rng.random_range(0.0..1.0_f32) < rate {
                c.weight = (c.weight + gaussian_f32(rng, sigma)).clamp(-3.0, 3.0);
                if allow_plasticity {
                    c.plasticity = (c.plasticity + gaussian_f32(rng, sigma * 0.1)).clamp(-0.5, 0.5);
                }
            }
        }
    }

    /// Re-roll a small fraction of hidden nodes' activation functions. This is
    /// the per-node activation gene at work: without it, a node's activation
    /// is fixed at the moment `mutate_add_node` creates it and can never
    /// adapt (mirrors `neural::Brain::mutate`'s activation re-roll).
    pub fn mutate_activation(&mut self, rng: &mut impl RngExt, rate: f32) {
        for n in self.nodes.iter_mut() {
            if n.kind != NodeKind::Hidden {
                continue;
            }
            if rng.random_range(0.0..1.0_f32) < rate {
                n.activation = Activation::ALL[rng.random_range(0..Activation::ALL.len())];
            }
        }
    }

    /// Randomly flip a small fraction of connections' enabled/disabled bit.
    /// Re-enabling a feedforward connection is only allowed if it keeps the
    /// feedforward subgraph acyclic, and a recurrent one only below
    /// `MAX_RECURRENT_CONNECTIONS`, otherwise the toggle is skipped.
    ///
    /// Toggles are applied *sequentially*: each re-enable's cycle check sees
    /// the graph with all earlier toggles already applied. A batch check
    /// against the pre-toggle graph let two mutually-cyclic disabled edges
    /// re-enable together in one call (proptest regression: seed
    /// 13029656406179874426 produced a 2-cycle this way).
    pub fn mutate_toggle_enabled(&mut self, rng: &mut impl RngExt, rate: f32) {
        let mut changed = false;
        for i in 0..self.connections.len() {
            if rng.random_range(0.0..1.0_f32) >= rate {
                continue;
            }
            let dormant = !self.connections[i].enabled;
            if dormant && self.connections[i].recurrent {
                if self.enabled_recurrent_count() >= MAX_RECURRENT_CONNECTIONS {
                    continue;
                }
            } else if dormant {
                // Re-enabling a connection could create a cycle if the graph
                // changed while the connection was disabled. Verify before
                // allowing it — recurrent edges skip the check since they
                // can't create feedforward cycles.
                let from_idx = self.id_to_index.get(&self.connections[i].in_node).copied();
                let to_idx = self.id_to_index.get(&self.connections[i].out_node).copied();
                match (from_idx, to_idx) {
                    (Some(f), Some(t)) if !self.would_create_cycle(f, t) => {}
                    _ => continue,
                }
            }
            self.connections[i].enabled = !self.connections[i].enabled;
            changed = true;
        }
        if changed {
            self.topo_cache = None;
        }
    }

    /// Compact, sorted `(innovation, weight)` list over all connection genes
    /// (enabled and disabled). Used for compatibility comparisons without
    /// keeping full genome clones around as species representatives.
    pub fn compatibility_key(&self) -> Vec<(u64, f32)> {
        // The recurrent bit is folded into the innovation's high bit so a
        // recurrent edge counts as a *different gene* than a feedforward edge
        // between the same nodes during speciation distance.
        let mut key: Vec<(u64, f32)> = self
            .connections
            .iter()
            .map(|c| (c.innovation | ((c.recurrent as u64) << 63), c.weight))
            .collect();
        key.sort_unstable_by_key(|&(inn, _)| inn);
        key
    }

    /// Classic NEAT compatibility distance between two `compatibility_key`s:
    /// `c1 * (E + D) / N + c3 * W` where `E + D` counts excess + disjoint
    /// genes, `W` is the mean weight difference of matching genes, and `N`
    /// is the gene count of the larger genome. Single sorted-merge pass,
    /// O(len_a + len_b), no allocation.
    pub fn compatibility_distance(a: &[(u64, f32)], b: &[(u64, f32)]) -> f32 {
        let mut i = 0;
        let mut j = 0;
        let mut mismatched = 0usize;
        let mut matching = 0usize;
        let mut weight_diff_sum = 0.0f32;
        while i < a.len() && j < b.len() {
            match a[i].0.cmp(&b[j].0) {
                std::cmp::Ordering::Equal => {
                    weight_diff_sum += (a[i].1 - b[j].1).abs();
                    matching += 1;
                    i += 1;
                    j += 1;
                }
                std::cmp::Ordering::Less => {
                    mismatched += 1;
                    i += 1;
                }
                std::cmp::Ordering::Greater => {
                    mismatched += 1;
                    j += 1;
                }
            }
        }
        mismatched += (a.len() - i) + (b.len() - j);
        let n = a.len().max(b.len()).max(1) as f32;
        let avg_weight_diff = if matching > 0 {
            weight_diff_sum / matching as f32
        } else {
            0.0
        };
        NEAT_COMPAT_GENE_COEFF * mismatched as f32 / n + NEAT_COMPAT_WEIGHT_COEFF * avg_weight_diff
    }

    /// Historical-markings crossover. The child inherits the *fitter*
    /// parent's full topology (nodes, connections, enabled flags — so the
    /// feedforward/acyclic invariant is preserved with zero repair cost,
    /// important at 10k-creature scale); for genes whose innovation numbers
    /// match in both parents, the weight is taken from either parent at
    /// random. Disjoint/excess genes come from the fitter parent, per the
    /// standard NEAT formulation. Latch state is reset for birth.
    pub fn crossover(fitter: &Self, other: &Self, rng: &mut impl RngExt) -> Self {
        let mut child = fitter.clone();
        let other_weights: HashMap<u64, f32> = other
            .connections
            .iter()
            .map(|c| (c.innovation, c.weight))
            .collect();
        for conn in child.connections.iter_mut() {
            if let Some(&w) = other_weights.get(&conn.innovation)
                && rng.random_range(0.0..1.0_f32) < 0.5
            {
                conn.weight = w;
            }
        }
        child.reset_state();
        child
    }
}

/// Coefficient on the excess+disjoint gene term of the compatibility distance.
pub const NEAT_COMPAT_GENE_COEFF: f32 = 1.0;
/// Coefficient on the average matching-weight-difference term.
pub const NEAT_COMPAT_WEIGHT_COEFF: f32 = 0.4;
/// Two genomes at or below this distance count as the same species (and are
/// allowed to produce a crossover child in `sim::reproduction_system`).
pub const NEAT_COMPATIBILITY_THRESHOLD: f32 = 1.5;

/// One NEAT species: a stable ID plus a compact representative key and the
/// member count from the most recent assignment pass.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeatSpecies {
    pub id: u32,
    pub representative: Vec<(u64, f32)>,
    pub member_count: usize,
}

/// Population-level NEAT speciation bookkeeping. Purely observational (used
/// for analytics and charts); reproduction gates crossover on direct
/// parent-vs-mate compatibility instead of species membership so the hot
/// path never depends on this resource being fresh.
#[derive(Resource, Debug, Clone, Default, Serialize, Deserialize)]
pub struct NeatSpeciation {
    pub species: Vec<NeatSpecies>,
    pub next_species_id: u32,
    /// Sim-time (seconds) of the last assignment pass.
    pub last_update: f32,
}

impl NeatSpeciation {
    /// Assign every genome key to the first species whose representative is
    /// within `NEAT_COMPATIBILITY_THRESHOLD`, creating new species for
    /// outliers. Representatives are refreshed to the first member assigned
    /// this pass; species that end the pass empty are retired.
    pub fn assign(&mut self, keys: impl Iterator<Item = Vec<(u64, f32)>>) {
        for s in self.species.iter_mut() {
            s.member_count = 0;
        }
        // Representatives refresh lazily: the first member matched to a
        // species this pass becomes its new representative.
        let mut refreshed = vec![false; self.species.len()];
        for key in keys {
            let found = self.species.iter().position(|s| {
                NeatGenome::compatibility_distance(&key, &s.representative)
                    <= NEAT_COMPATIBILITY_THRESHOLD
            });
            match found {
                Some(idx) => {
                    self.species[idx].member_count += 1;
                    if idx < refreshed.len() && !refreshed[idx] {
                        self.species[idx].representative = key;
                        refreshed[idx] = true;
                    }
                }
                None => {
                    let id = self.next_species_id;
                    self.next_species_id += 1;
                    self.species.push(NeatSpecies {
                        id,
                        representative: key,
                        member_count: 1,
                    });
                }
            }
        }
        self.species.retain(|s| s.member_count > 0);
    }

    pub fn species_count(&self) -> usize {
        self.species.len()
    }
}

/// Keep only the `max_incoming` strongest (by `|weight|`) entries in
/// `sources`, pushing a `ConnectionGene` for each into `connections`. Used by
/// `NeatGenome::from_brain_pruned` to sparsify a dense fixed-brain layer.
fn prune_and_push(
    connections: &mut Vec<ConnectionGene>,
    tracker: &mut InnovationTracker,
    sources: &mut [(NodeId, f32)],
    max_incoming: usize,
    target_id: NodeId,
) {
    sources.sort_by(|a, b| {
        b.1.abs()
            .partial_cmp(&a.1.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for &(src_id, weight) in sources.iter().take(max_incoming) {
        if weight == 0.0 {
            continue;
        }
        let innovation = tracker.connection_innovation(src_id, target_id);
        connections.push(ConnectionGene {
            in_node: src_id,
            out_node: target_id,
            weight,
            enabled: true,
            innovation,
            recurrent: false,
            plasticity: 0.0,
        });
    }
}

/// Push a bias connection (always kept, never pruned — a neuron's baseline
/// output level matters regardless of how many input weights survive pruning).
fn push_bias_connection(
    connections: &mut Vec<ConnectionGene>,
    tracker: &mut InnovationTracker,
    bias_id: NodeId,
    target_id: NodeId,
    bias_weight: f32,
) {
    let innovation = tracker.connection_innovation(bias_id, target_id);
    connections.push(ConnectionGene {
        in_node: bias_id,
        out_node: target_id,
        weight: bias_weight,
        enabled: true,
        innovation,
        recurrent: false,
        plasticity: 0.0,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(42)
    }

    #[test]
    fn new_minimal_has_expected_topology() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let genome = NeatGenome::new_minimal(4, 3, &mut tracker, &mut r);
        // 4 inputs + 1 bias + 3 outputs, no hidden nodes yet.
        assert_eq!(genome.node_count(), 8);
        assert_eq!(genome.hidden_node_count(), 0);
        // Fully connected (4 inputs + 1 bias) -> 3 outputs.
        assert_eq!(genome.connection_count(), 5 * 3);
        // Every connection gets a unique innovation number.
        let mut innovations: Vec<u64> = genome.connections().iter().map(|c| c.innovation).collect();
        innovations.sort_unstable();
        innovations.dedup();
        assert_eq!(innovations.len(), genome.connection_count());
    }

    #[test]
    fn forward_produces_finite_bounded_outputs() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let mut genome = NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
        let inputs = [0.5_f32; N_INPUTS];
        let out = genome.forward(&inputs);
        for v in out {
            assert!(v.is_finite());
            assert!(
                (-1.0..=1.0).contains(&v),
                "output layer must stay Tanh-bounded, got {}",
                v
            );
        }
    }

    #[test]
    fn mutate_add_node_splits_connection_correctly() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let mut genome = NeatGenome::new_minimal(3, 1, &mut tracker, &mut r);
        let before_nodes = genome.node_count();
        let before_conns = genome.connection_count();
        let ok = genome.mutate_add_node(&mut tracker, &mut r);
        assert!(ok);
        assert_eq!(genome.node_count(), before_nodes + 1);
        assert_eq!(genome.connection_count(), before_conns + 2);
        assert_eq!(genome.hidden_node_count(), 1);
        assert_eq!(genome.enabled_connection_count(), before_conns - 1 + 2);
        // Exactly one connection should now be disabled (the one that was split).
        let disabled_count = genome.connections().iter().filter(|c| !c.enabled).count();
        assert_eq!(disabled_count, 1);
    }

    #[test]
    fn mutate_activation_re_rolls_hidden_node_activations() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let mut genome = NeatGenome::new_minimal(3, 1, &mut tracker, &mut r);
        // Grow a few hidden nodes so there is something to mutate.
        for _ in 0..4 {
            genome.mutate_add_node(&mut tracker, &mut r);
        }
        let before: Vec<Activation> = genome.nodes().iter().map(|n| n.activation).collect();
        // At rate 1.0 every hidden node re-rolls; inputs/outputs keep Tanh/Linear.
        genome.mutate_activation(&mut r, 1.0);
        let after: Vec<Activation> = genome.nodes().iter().map(|n| n.activation).collect();
        assert_eq!(before.len(), after.len());
        for (i, n) in genome.nodes().iter().enumerate() {
            if n.kind != NodeKind::Hidden {
                assert_eq!(before[i], after[i], "non-hidden nodes must not mutate");
            }
        }
        // With 4 hidden nodes at rate 1.0 over 12 variants, at least one
        // should land on a different activation (P(fail) < 1e-3).
        let hidden_changed = genome
            .nodes()
            .iter()
            .enumerate()
            .filter(|(_, n)| n.kind == NodeKind::Hidden)
            .any(|(i, _)| before[i] != after[i]);
        assert!(hidden_changed, "rate 1.0 should change some activations");
    }

    #[test]
    fn mutate_add_connection_never_creates_a_cycle() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let mut genome = NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
        for _ in 0..100 {
            let coin: f32 = r.random_range(0.0..1.0);
            if coin < 0.5 {
                genome.mutate_add_node(&mut tracker, &mut r);
            } else {
                genome.mutate_add_connection(&mut tracker, &mut r, false);
            }
            // Forward pass internally recomputes/validates the topo order via
            // debug_assert; also exercise it directly to be sure.
            let inputs = [0.1_f32; N_INPUTS];
            let out = genome.forward(&inputs);
            for v in out {
                assert!(v.is_finite());
            }
        }
    }

    /// Regression for a proptest-discovered bug (seed 13029656406179874426):
    /// `mutate_toggle_enabled` used to check every re-enable against the
    /// pre-toggle graph, so two mutually-cyclic disabled edges could be
    /// re-enabled in one batch and form a 2-cycle. Sequential application
    /// keeps the feedforward subgraph acyclic — `forward` asserts on it.
    /// Hebbian learning: a plastic synapse accumulates pre·post correlation
    /// into `weight_delta` during the creature's lifetime, and `reset_state`
    /// at birth returns the genome to its baseline (learned state is not
    /// inherited).
    #[test]
    fn hebbian_learning_accumulates_and_resets_at_birth() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let mut genome = NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
        // Make the first enabled connection plastic with a positive rate.
        let ci = genome.connections.iter().position(|c| c.enabled).unwrap();
        genome.connections[ci].plasticity = 0.3;
        let baseline_delta = genome.weight_delta.get(ci).copied().unwrap_or(0.0);
        let inputs = [0.7_f32; N_INPUTS];
        for _ in 0..5 {
            genome.forward(&inputs);
        }
        let learned = genome.weight_delta[ci];
        assert!(
            learned != baseline_delta,
            "plastic synapse should accumulate a learned delta, got {learned}"
        );
        assert!(
            learned.abs() <= 1.5,
            "learned delta stays bounded: {learned}"
        );
        // Birth reset: offspring start from baseline weights.
        genome.reset_state();
        assert_eq!(
            genome.weight_delta[ci], 0.0,
            "reset_state must clear learned weight deltas"
        );
    }

    #[test]
    fn warmed_neat_brain_resumes_after_ron_roundtrip() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let mut brain = NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
        assert!(brain.mutate_add_node(&mut tracker, &mut r));
        let hidden = brain.nodes.last_mut().unwrap();
        hidden.activation = Activation::Latch;
        let id = hidden.id;
        brain.connections.push(ConnectionGene {
            in_node: id,
            out_node: id,
            weight: 0.4,
            enabled: true,
            innovation: tracker.connection_innovation(id, id),
            recurrent: true,
            plasticity: 0.1,
        });
        let warmup = [0.5; N_INPUTS];
        for _ in 0..8 {
            brain.forward(&warmup);
        }
        assert!(brain.node_state.iter().any(|&v| v != 0.0));
        assert!(*brain.weight_delta.last().unwrap() > 0.0);

        let saved = ron::ser::to_string(&brain).unwrap();
        assert!(!saved.contains("topo_cache"));
        // Older saves persisted the order but omitted both edge lists.
        let order = ron::ser::to_string(&brain.topo_cache).unwrap();
        let legacy = saved.replacen("nodes:", &format!("topo_cache:{order},nodes:"), 1);
        assert!(legacy.contains("topo_cache:Some("));

        for record in [saved, legacy] {
            let mut control = brain.clone();
            let mut loaded: NeatGenome = ron::from_str(&record).unwrap();
            assert!(loaded.topo_cache.is_none());
            assert_eq!(loaded.values_prev, control.values_prev);
            assert_eq!(loaded.weight_delta, control.weight_delta);
            assert_eq!(loaded.node_state, control.node_state);
            if record.contains("topo_cache") {
                // The inspector can evaluate a loaded brain before the next tick.
                let preview = loaded.forward_with_activations(&warmup);
                assert_eq!(preview, control.forward_with_activations(&warmup));
            }
            for tick in 0..100 {
                let inputs = [tick as f32 * 0.01 - 0.5; N_INPUTS];
                assert_eq!(loaded.forward(&inputs), control.forward(&inputs));
                assert_eq!(loaded.values_prev, control.values_prev);
                assert_eq!(loaded.weight_delta, control.weight_delta);
                assert_eq!(loaded.node_state, control.node_state);
            }
            loaded.reset_state();
            assert!(loaded.values_prev.iter().all(|&v| v == 0.0));
            assert!(loaded.weight_delta.iter().all(|&v| v == 0.0));
            assert!(loaded.node_state.iter().all(|&v| v == 0.0));
        }
    }

    #[test]
    fn toggle_enabled_batch_cannot_create_cycles() {
        let mut tracker = InnovationTracker::new();
        let mut r = StdRng::seed_from_u64(13029656406179874426);
        let mut genome = NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
        for _ in 0..25 {
            match r.random_range(0..4u8) {
                0 => {
                    genome.mutate_add_node(&mut tracker, &mut r);
                }
                1 => {
                    genome.mutate_add_connection(&mut tracker, &mut r, false);
                }
                2 => genome.mutate_toggle_enabled(&mut r, 0.1),
                _ => genome.mutate_weights(&mut r, 0.2, 0.5, true),
            }
            let out = genome.forward(&[0.1_f32; N_INPUTS]);
            for v in out {
                assert!(v.is_finite());
            }
        }
    }

    /// Eight recurrent edges and a dormant ninth. Neither switching it on nor
    /// splitting an edge may pass the limit.
    #[test]
    fn no_mutation_passes_the_recurrent_limit() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let mut genome = NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
        let outputs = genome.nodes().iter().filter(|n| n.kind == NodeKind::Output);
        let outputs: Vec<NodeId> = outputs.map(|n| n.id).collect();
        let pairs = outputs
            .iter()
            .flat_map(|a| outputs.iter().map(move |b| (*a, *b)));
        for (k, (in_node, out_node)) in pairs.take(MAX_RECURRENT_CONNECTIONS + 1).enumerate() {
            genome.connections.push(ConnectionGene {
                in_node,
                out_node,
                weight: 1.0,
                enabled: k < MAX_RECURRENT_CONNECTIONS,
                innovation: tracker.connection_innovation(in_node, out_node),
                recurrent: true,
                plasticity: 0.0,
            });
        }
        genome.topo_cache = None;
        let last = genome.connections.len() - 1;
        for c in &mut genome.connections[..last] {
            c.enabled &= c.recurrent;
        }
        let dormant = genome.connections.split_off(last);
        let mut full = genome.clone();
        full.connections.extend(dormant);
        // Often only the ninth is switched, sometimes another goes off first.
        let mut reached = 0;
        for _ in 0..400 {
            let mut child = full.clone();
            child.mutate_toggle_enabled(&mut r, 0.1);
            assert!(child.enabled_recurrent_count() <= MAX_RECURRENT_CONNECTIONS);
            reached += usize::from(child.connections[last].enabled);
        }
        assert!(reached > 0, "the ninth has to come on when there is room");
        // Every live edge starts out recurrent, so the first split takes one.
        for _ in 0..20 {
            assert!(genome.mutate_add_node(&mut tracker, &mut r));
            assert_eq!(genome.enabled_recurrent_count(), MAX_RECURRENT_CONNECTIONS);
            assert!(
                genome
                    .forward(&[0.1; N_INPUTS])
                    .iter()
                    .all(|v| v.is_finite())
            );
        }
    }

    /// A recurrent edge must read the source node's value from the *previous*
    /// forward pass — a one-tick delay line. Verified with a self-loop on a
    /// Linear hidden node fed by the bias: hidden(t) = 1 + hidden(t-1).
    #[test]
    fn recurrent_self_loop_reads_previous_tick() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let mut genome = NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
        let bias_id = genome
            .nodes()
            .iter()
            .find(|n| n.kind == NodeKind::Bias)
            .unwrap()
            .id;
        let out_id = genome
            .nodes()
            .iter()
            .find(|n| n.kind == NodeKind::Output)
            .unwrap()
            .id;
        // Hand-build a hidden node with bias -> hidden (w=1) and a recurrent
        // self-loop (w=1), so hidden(t) = 1 + hidden(t-1).
        let hidden_id = tracker.alloc_node_id();
        genome.id_to_index.insert(hidden_id, genome.nodes.len());
        genome.nodes.push(NodeGene {
            id: hidden_id,
            kind: NodeKind::Hidden,
            activation: Activation::Linear,
        });
        genome.node_state.push(0.0);
        genome.connections.push(ConnectionGene {
            in_node: bias_id,
            out_node: hidden_id,
            weight: 1.0,
            enabled: true,
            innovation: tracker.connection_innovation(bias_id, hidden_id),
            recurrent: false,
            plasticity: 0.0,
        });
        genome.connections.push(ConnectionGene {
            in_node: hidden_id,
            out_node: out_id,
            weight: 1.0,
            enabled: true,
            innovation: tracker.connection_innovation(hidden_id, out_id),
            recurrent: false,
            plasticity: 0.0,
        });
        genome.connections.push(ConnectionGene {
            in_node: hidden_id,
            out_node: hidden_id,
            weight: 1.0,
            enabled: true,
            innovation: tracker.connection_innovation(hidden_id, hidden_id),
            recurrent: true,
            plasticity: 0.0,
        });
        genome.topo_cache = None;

        let inputs = [0.0_f32; N_INPUTS];
        let hidden_idx = genome.id_to_index[&hidden_id];
        genome.forward(&inputs);
        let tick1 = genome.values_prev[hidden_idx];
        genome.forward(&inputs);
        let tick2 = genome.values_prev[hidden_idx];
        genome.forward(&inputs);
        let tick3 = genome.values_prev[hidden_idx];
        assert!(
            (tick1 - 1.0).abs() < 1e-5 && (tick2 - 2.0).abs() < 1e-5 && (tick3 - 3.0).abs() < 1e-5,
            "recurrent self-loop should act as a one-tick delay: got {tick1} -> {tick2} -> {tick3}"
        );
    }

    #[test]
    fn is_valid_pair_rejects_bad_endpoints_and_duplicates() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let mut genome = NeatGenome::new_minimal(2, 1, &mut tracker, &mut r);
        // A self-loop on an Input node is invalid (inputs can't be
        // destinations); a self-loop on a Hidden node is a valid *pair* — it
        // becomes a recurrent edge when Level 5 is unlocked.
        assert!(!genome.is_valid_pair(0, 0));
        assert!(genome.mutate_add_node(&mut tracker, &mut r));
        let hidden_idx = genome
            .nodes()
            .iter()
            .position(|n| n.kind == NodeKind::Hidden)
            .unwrap();
        assert!(genome.is_valid_pair(hidden_idx, hidden_idx));
        // Input -> Output already exists in a fully-connected minimal genome.
        let out_idx = genome
            .nodes()
            .iter()
            .position(|n| n.kind == NodeKind::Output)
            .unwrap();
        assert!(!genome.is_valid_pair(0, out_idx));
        // Output can never be a source.
        assert!(!genome.is_valid_pair(out_idx, 0));
    }

    #[test]
    fn innovation_tracker_dedups_within_window_and_diverges_after_clear() {
        let mut tracker = InnovationTracker::new();
        let a = tracker.connection_innovation(1, 2);
        let b = tracker.connection_innovation(1, 2);
        assert_eq!(
            a, b,
            "same edge requested twice should reuse the innovation number"
        );

        tracker.clear_recent_window();
        let c = tracker.connection_innovation(1, 2);
        assert_ne!(
            a, c,
            "after clearing the window, the same edge should get a fresh number"
        );
    }

    #[test]
    fn split_node_id_dedups_within_window() {
        let mut tracker = InnovationTracker::new();
        let inn = tracker.connection_innovation(0, 1);
        let node_a = tracker.split_node_id(inn);
        let node_b = tracker.split_node_id(inn);
        assert_eq!(
            node_a, node_b,
            "splitting the same connection twice should reuse the node id"
        );
    }

    #[test]
    fn latch_node_persists_state_across_forward_calls() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let mut genome = NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
        genome.mutate_add_node(&mut tracker, &mut r);
        // Force the new hidden node to use Latch.
        let hidden_idx = genome
            .nodes()
            .iter()
            .position(|n| n.kind == NodeKind::Hidden)
            .unwrap();
        genome.nodes[hidden_idx].activation = Activation::Latch;

        let inputs = [1.0_f32; N_INPUTS];
        let _ = genome.forward(&inputs);
        let state_after_first = genome.node_state[hidden_idx];
        let _ = genome.forward(&inputs);
        let state_after_second = genome.node_state[hidden_idx];
        assert_ne!(state_after_first, 0.0);
        assert_ne!(
            state_after_first, state_after_second,
            "latch state should keep integrating across calls"
        );
    }

    #[test]
    fn reset_state_clears_latch_memory() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let mut genome = NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
        genome.mutate_add_node(&mut tracker, &mut r);
        let hidden_idx = genome
            .nodes()
            .iter()
            .position(|n| n.kind == NodeKind::Hidden)
            .unwrap();
        genome.nodes[hidden_idx].activation = Activation::Latch;

        let inputs = [1.0_f32; N_INPUTS];
        let _ = genome.forward(&inputs);
        assert_ne!(genome.node_state[hidden_idx], 0.0);
        genome.reset_state();
        assert!(genome.node_state.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn from_brain_pruned_has_expected_topology_and_stays_bounded() {
        use crate::neural::Brain;
        let brain = Brain::from_seed(0xBEEF);
        let mut tracker = InnovationTracker::new();
        let mut genome = NeatGenome::from_brain_pruned(&brain, 4, &mut tracker);

        let expected_hidden = brain.size.h1_count() + brain.size.h2_count();
        // Same node layout as the fixed brain: inputs + bias + h1 + h2 + outputs.
        assert_eq!(
            genome.node_count(),
            N_INPUTS + 1 + expected_hidden + N_OUTPUTS
        );
        assert_eq!(genome.hidden_node_count(), expected_hidden);

        // At most (max_incoming + 1 bias) connections feed each non-input node.
        let max_possible = (expected_hidden + N_OUTPUTS) * 5;
        assert!(genome.connection_count() <= max_possible);

        let inputs = [0.3_f32; N_INPUTS];
        let out = genome.forward(&inputs);
        for v in out {
            assert!(v.is_finite());
            assert!((-1.0..=1.0).contains(&v));
        }
    }

    #[test]
    fn from_brain_pruned_random_brain_produces_valid_outputs() {
        // The new seed_survival returns a random brain; pruning should still
        // preserve the input/output topology and produce bounded outputs.
        let brain = Brain::seed_survival();
        let mut tracker = InnovationTracker::new();
        let mut genome = NeatGenome::from_brain_pruned(&brain, 4, &mut tracker);

        let inputs = [0.3_f32; N_INPUTS];
        let out = genome.forward(&inputs);
        for v in out {
            assert!(v.is_finite());
            assert!((-1.0..=1.0).contains(&v));
        }
    }

    #[test]
    fn mutate_weights_stays_within_clamp_bounds() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let mut genome = NeatGenome::new_minimal(3, 2, &mut tracker, &mut r);
        for _ in 0..50 {
            genome.mutate_weights(&mut r, 1.0, 5.0, true);
        }
        for c in genome.connections() {
            assert!(c.weight >= -3.0 && c.weight <= 3.0);
            assert!(c.weight.is_finite());
        }
    }

    #[test]
    fn toggle_enabled_preserves_acyclicity_under_mutation() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let mut genome = NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
        for _ in 0..200 {
            let coin: f32 = r.random_range(0.0..1.0);
            if coin < 0.3 {
                genome.mutate_add_node(&mut tracker, &mut r);
            } else if coin < 0.6 {
                genome.mutate_add_connection(&mut tracker, &mut r, false);
            } else {
                genome.mutate_toggle_enabled(&mut r, 0.2);
            }
            genome.mutate_weights(&mut r, 0.5, 0.3, true);
            // forward() recomputes and validates the topological order, so a
            // cyclic topology would panic here.
            let inputs = [0.1_f32; N_INPUTS];
            let out = genome.forward(&inputs);
            for v in out {
                assert!(v.is_finite());
            }
        }
    }

    #[test]
    fn compatibility_distance_zero_for_identical_keys() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let genome = NeatGenome::new_minimal(2, 1, &mut tracker, &mut r);
        let key = genome.compatibility_key();
        assert_eq!(NeatGenome::compatibility_distance(&key, &key), 0.0);
    }

    #[test]
    fn compatibility_distance_reflects_weight_differences() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let parent = NeatGenome::new_minimal(2, 1, &mut tracker, &mut r);
        let mut child = parent.clone();
        child.mutate_weights(&mut r, 1.0, 5.0, true);
        let key_a = parent.compatibility_key();
        let key_b = child.compatibility_key();
        let dist = NeatGenome::compatibility_distance(&key_a, &key_b);
        assert!(
            dist > 0.0,
            "different weights should produce a positive distance"
        );
        assert!(
            dist < NEAT_COMPATIBILITY_THRESHOLD,
            "identical topology with only weight drift should stay within species threshold"
        );
    }

    #[test]
    fn crossover_preserves_fitter_topology_and_stays_acyclic() {
        let mut tracker = InnovationTracker::new();
        let mut r = rng();
        let fitter = NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
        let mut other = fitter.clone();
        other.mutate_weights(&mut r, 1.0, 5.0, true);

        let mut child = NeatGenome::crossover(&fitter, &other, &mut r);
        assert_eq!(child.node_count(), fitter.node_count());
        assert_eq!(child.connection_count(), fitter.connection_count());

        // forward() validates the topological order, so a cyclic child would panic.
        let inputs = [0.5_f32; N_INPUTS];
        let out = child.forward(&inputs);
        for v in out {
            assert!(v.is_finite());
        }
    }

    #[test]
    fn speciation_groups_identical_keys_into_one_species() {
        let mut speciation = NeatSpeciation::default();
        let key = vec![(1, 0.5), (2, 0.5)];
        speciation.assign(vec![key.clone(), key].into_iter());
        assert_eq!(speciation.species_count(), 1);
        assert_eq!(speciation.species[0].member_count, 2);
    }

    #[test]
    fn speciation_creates_distinct_species_for_distant_keys() {
        let mut speciation = NeatSpeciation::default();
        let key_a = vec![(1, 0.5), (2, 0.5)];
        let key_b = vec![(100, 0.5), (200, 0.5)];
        speciation.assign(vec![key_a, key_b].into_iter());
        assert_eq!(speciation.species_count(), 2);
    }

    // ── P5-2 property tests ──────────────────────────────────────────────

    mod props {
        use super::*;
        use proptest::prelude::*;

        proptest! {
            /// Any sequence of structural mutations keeps the genome acyclic —
            /// verified by the topo-order assertion inside `forward`, plus a
            /// direct `topo_order` check, plus finite outputs.
            #[test]
            fn structural_mutations_preserve_acyclicity(
                seed in proptest::num::u64::ANY,
                n_mutations in 1usize..40,
            ) {
                let mut tracker = InnovationTracker::new();
                let mut r = StdRng::seed_from_u64(seed);
                let mut genome =
                    NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
                for _ in 0..n_mutations {
                    match r.random_range(0..4u8) {
                        0 => {
                            genome.mutate_add_node(&mut tracker, &mut r);
                        }
                        1 => {
                            genome.mutate_add_connection(&mut tracker, &mut r, false);
                        }
                        2 => genome.mutate_toggle_enabled(&mut r, 0.1),
                        _ => genome.mutate_weights(&mut r, 0.2, 0.5, true),
                    }
                    // panics (assert inside topo_order) if a cycle formed.
                    let out = genome.forward(&[0.1_f32; N_INPUTS]);
                    for v in out {
                        prop_assert!(v.is_finite());
                    }
                }
            }

            /// With Level 5 enabled, cyclic edges become recurrent delay
            /// lines — the feedforward subgraph must stay acyclic (the
            /// `compute_topo_order` assert covers it) and outputs finite.
            #[test]
            fn structural_mutations_with_recurrence_stay_finite(
                seed in proptest::num::u64::ANY,
                n_mutations in 1usize..40,
            ) {
                let mut tracker = InnovationTracker::new();
                let mut r = StdRng::seed_from_u64(seed);
                let mut genome =
                    NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
                for _ in 0..n_mutations {
                    match r.random_range(0..4u8) {
                        0 => {
                            genome.mutate_add_node(&mut tracker, &mut r);
                        }
                        1 => {
                            genome.mutate_add_connection(&mut tracker, &mut r, true);
                        }
                        2 => genome.mutate_toggle_enabled(&mut r, 0.1),
                        _ => genome.mutate_weights(&mut r, 0.2, 0.5, true),
                    }
                    let out = genome.forward(&[0.1_f32; N_INPUTS]);
                    for v in out {
                        prop_assert!(v.is_finite());
                    }
                    prop_assert!(
                        genome.enabled_recurrent_count() <= MAX_RECURRENT_CONNECTIONS,
                        "recurrent cap exceeded"
                    );
                }
            }

            /// Weight mutation keeps every weight finite.
            #[test]
            fn weight_mutation_keeps_weights_finite(
                seed in proptest::num::u64::ANY,
                rate in 0.0f32..1.0,
                sigma in 0.0f32..5.0,
            ) {
                let mut tracker = InnovationTracker::new();
                let mut r = StdRng::seed_from_u64(seed);
                let mut genome =
                    NeatGenome::new_minimal(N_INPUTS, N_OUTPUTS, &mut tracker, &mut r);
                genome.mutate_weights(&mut r, rate, sigma, true);
                for c in genome.connections() {
                    prop_assert!(c.weight.is_finite());
                }
            }
        }
    }
}
