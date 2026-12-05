//! Cross-map world path graph parser, limit evaluator, and route planner
//! (`\settings\PathFinder\WorldPathInfo.txt` & `\settings\PathFinder\WorldPathLimits.txt`).
//!
//! Legacy anchor: `z_unpacked.exe` `VA 0x00616310..0x006178a5`, `0x005fcb80..0x005fd148`.
//! See `docs/evidence/quest-markers-and-crossmap-seam.md` §4 & Addendum (2026-12-04).

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};

use jx2_data::{decode_text, load_tab_from_vfs, DataError, TabDocument};
use jx2_vfs::{hash_file_name, Vfs};

/// Virtual path to the cross-map edge table (`g_FileNameHash = 0xa4c9dd8c`).
pub const WORLD_PATH_INFO_PATH: &str = r"\settings\PathFinder\WorldPathInfo.txt";

/// Virtual path to the cross-map level/copper limit table (`g_FileNameHash = 0x98c656ee`).
pub const WORLD_PATH_LIMITS_PATH: &str = r"\settings\PathFinder\WorldPathLimits.txt";

const MAX_NPC_SLOTS: usize = 4;
const MAX_SEL_CHAIN_SLOTS: usize = 11;

/// Transition mechanism for a cross-map edge (`Type 1..=5` in `WorldPathInfo.txt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldPathEdgeKind {
    /// `Type 1` (`WayOutFactionNPC`): teleporter NPC with per-faction `SelIndexs_0..10` chains.
    FactionNpc {
        npc_positions: Vec<(String, (i32, i32))>,
        sel_chains: Vec<Vec<u32>>,
        source_script_file: String,
    },
    /// `Type 2` (`WayOutNPC`): general teleporter NPC with up to 4 `(NpcName_k, Position_k)` pairs.
    Npc {
        npc_positions: Vec<(String, (i32, i32))>,
        sel_chains: Vec<Vec<u32>>,
        source_script_file: String,
    },
    /// `Type 3` (`WayOutTrap`): map boundary trap walked to on foot.
    Trap {
        src_cell: (i32, i32),
        source_script_file: String,
    },
    /// `Type 4` (`WayOutRapid`): rapid-travel waypoint (`Position_0`, `SelIndexs_0`).
    Rapid {
        src_cell: (i32, i32),
        sel_chain: Vec<u32>,
    },
    /// `Type 5` (`WayOutScroll`): consumable town-portal / destination scroll (`ScrollType` `G;D;P`).
    Scroll { scroll_gdp: (u16, u16, u16) },
}

impl WorldPathEdgeKind {
    /// Returns the legacy numeric edge type (`1..=5`).
    #[inline]
    pub const fn type_id(&self) -> u8 {
        match self {
            Self::FactionNpc { .. } => 1,
            Self::Npc { .. } => 2,
            Self::Trap { .. } => 3,
            Self::Rapid { .. } => 4,
            Self::Scroll { .. } => 5,
        }
    }

    /// Returns the script file used for `WorldPathLimits` lookup, if applicable (`Type 1..=3`).
    #[inline]
    pub fn source_script_file(&self) -> Option<&str> {
        match self {
            Self::FactionNpc {
                source_script_file, ..
            }
            | Self::Npc {
                source_script_file, ..
            }
            | Self::Trap {
                source_script_file, ..
            } => Some(source_script_file.as_str()),
            Self::Rapid { .. } | Self::Scroll { .. } => None,
        }
    }

    /// Returns the 1-based dialog selection chain for `faction` on `FactionNpc`, `Npc`, or `Rapid`.
    pub fn sel_chain_for_faction(&self, faction: u8) -> Option<&[u32]> {
        match self {
            Self::FactionNpc { sel_chains, .. } => sel_chains
                .get(usize::from(faction))
                .filter(|chain| !chain.is_empty())
                .map(Vec::as_slice),
            Self::Npc { sel_chains, .. } => sel_chains
                .first()
                .filter(|chain| !chain.is_empty())
                .map(Vec::as_slice),
            Self::Rapid { sel_chain, .. } => {
                (!sel_chain.is_empty()).then_some(sel_chain.as_slice())
            }
            Self::Trap { .. } | Self::Scroll { .. } => None,
        }
    }

    /// Returns the scroll `(Genre, Detail, Particular)` item key for `Scroll` edges.
    #[inline]
    pub const fn scroll_gdp(&self) -> Option<(u16, u16, u16)> {
        match self {
            Self::Scroll { scroll_gdp } => Some(*scroll_gdp),
            _ => None,
        }
    }
}

/// Directed cross-map transition parsed from `WorldPathInfo.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldPathEdge {
    /// `Some(map_id)` for map-scoped edges (`Type 1..=3`), `None` for global edges (`Type 4..=5`).
    pub source_map_id: Option<u16>,
    pub target_map_id: u16,
    pub kind: WorldPathEdgeKind,
}

/// One level-bracket rule from `WorldPathLimits.txt` (`<max_level>;<copper_cost>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathLimitTier {
    /// Inclusive upper level bound for this tier.
    pub max_level: u16,
    /// Required copper cost, or negative (`-1`) when blocked up to `max_level`.
    pub copper_cost: i32,
}

/// Eligibility outcome for evaluating `WorldPathLimits` against a player's level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathLimitDecision {
    Allowed { copper_cost: u32 },
    Blocked,
}

/// Player travel state evaluated during cross-map route planning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerTravelContext {
    pub level: u16,
    pub faction: u8,
    /// Available money in copper (matches `KItemList::GetMoney(ROOM_BAG)` — `0x2` at `z_unpacked.exe` `0x005fd116` / `0x005fd121`).
    pub silver: u64,
    /// Available `WayOutScroll` `(Genre, Detail, Particular)` keys currently in player inventory.
    pub available_scrolls: Vec<(u16, u16, u16)>,
    /// When `false`, skips edges with non-zero copper cost (`0x005fd10a` free-only mode).
    pub allow_paid: bool,
    /// When `true`, allows `Type 4` (`WayOutRapid`) global edges during route planning.
    pub allow_rapid: bool,
}

impl Default for PlayerTravelContext {
    fn default() -> Self {
        Self {
            level: 1,
            faction: 0,
            silver: 0,
            available_scrolls: Vec::new(),
            allow_paid: true,
            allow_rapid: false,
        }
    }
}

/// Concrete hop in a planned cross-map route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldPathHop {
    pub from_map_id: u16,
    pub to_map_id: u16,
    pub copper_cost: u32,
    pub kind: WorldPathEdgeKind,
}

/// Active multi-map travel plan tracked by `AutoMoveController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossMapPlan {
    pub hops: VecDeque<WorldPathHop>,
    pub final_dest_mps: Option<(i32, i32)>,
}

/// Result of advancing a [`CrossMapPlan`] upon receiving a map transition (`S2C 0x22`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossMapAdvance {
    /// Popped the completed hop; another hop remains for `new_map_id`.
    NextHop,
    /// Popped the final hop; player is now on the destination map.
    ArrivedFinalMap { dest_mps: Option<(i32, i32)> },
    /// `new_map_id` did not match the expected next hop destination.
    UnexpectedMap,
}

impl CrossMapPlan {
    /// Creates a new cross-map plan from a hop sequence and optional final destination MPS coordinate.
    pub fn new(
        hops: impl Into<VecDeque<WorldPathHop>>,
        final_dest_mps: Option<(i32, i32)>,
    ) -> Self {
        Self {
            hops: hops.into(),
            final_dest_mps,
        }
    }

    /// Returns the front hop if it originates from `current_map_id`.
    pub fn active_hop(&self, current_map_id: u16) -> Option<&WorldPathHop> {
        self.hops
            .front()
            .filter(|hop| hop.from_map_id == current_map_id)
    }

    /// Returns the map ID expected upon completing the current front hop.
    pub fn expected_next_map_id(&self) -> Option<u16> {
        self.hops.front().map(|hop| hop.to_map_id)
    }

    /// Returns `true` when all cross-map hops have been completed.
    #[inline]
    pub fn is_on_final_map(&self) -> bool {
        self.hops.is_empty()
    }

    /// Consumes the front hop when `new_map_id` matches its destination.
    pub fn advance_on_map_change(&mut self, new_map_id: u16) -> CrossMapAdvance {
        match self.hops.front() {
            Some(hop) if hop.to_map_id == new_map_id => {
                self.hops.pop_front();
                if self.hops.is_empty() {
                    CrossMapAdvance::ArrivedFinalMap {
                        dest_mps: self.final_dest_mps,
                    }
                } else {
                    CrossMapAdvance::NextHop
                }
            }
            _ => CrossMapAdvance::UnexpectedMap,
        }
    }
}

/// Parsed cross-map navigation graph and eligibility limit table.
#[derive(Debug, Clone, Default)]
pub struct WorldPathGraph {
    /// Map-scoped outgoing edges (`Type 1..=3`), keyed by `source_map_id`.
    edges_by_source: HashMap<u16, Vec<WorldPathEdge>>,
    /// Global rapid-travel edges (`Type 4`), usable from any map when enabled.
    rapid_edges: Vec<WorldPathEdge>,
    /// Global scroll edges (`Type 5`), usable from any map when the scroll is available.
    scroll_edges: Vec<WorldPathEdge>,
    /// Eligibility limits keyed by `(g_FileNameHash(script_file), target_map_id)`.
    limits: HashMap<(u32, u16), Vec<PathLimitTier>>,
}

impl WorldPathGraph {
    /// Loads `WorldPathInfo.txt` and `WorldPathLimits.txt` from the VFS.
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, DataError> {
        let info_doc = load_tab_from_vfs(vfs, WORLD_PATH_INFO_PATH)?;
        let limits_doc = match load_tab_from_vfs(vfs, WORLD_PATH_LIMITS_PATH) {
            Ok(doc) => Some(doc),
            Err(DataError::FileNotFound(_)) => None,
            Err(err) => return Err(err),
        };
        Ok(Self::from_tab_documents(&info_doc, limits_doc.as_ref()))
    }

    /// Parses raw TSV bytes (auto-detecting UTF-8 / GBK / TCVN3) for both pathfinder tables.
    pub fn from_bytes(info_bytes: &[u8], limits_bytes: Option<&[u8]>) -> Result<Self, DataError> {
        let info_text = decode_text(info_bytes);
        let limits_text = limits_bytes.map(decode_text);
        Self::parse(&info_text, limits_text.as_deref())
    }

    /// Parses UTF-8 TSV text for `WorldPathInfo.txt` and optional `WorldPathLimits.txt`.
    pub fn parse(info_tsv: &str, limits_tsv: Option<&str>) -> Result<Self, DataError> {
        let info_doc = TabDocument::parse(info_tsv)?;
        let limits_doc = match limits_tsv {
            Some(text) => Some(TabDocument::parse(text)?),
            None => None,
        };
        Ok(Self::from_tab_documents(&info_doc, limits_doc.as_ref()))
    }

    /// Builds a [`WorldPathGraph`] from already-parsed [`TabDocument`] instances.
    pub fn from_tab_documents(info: &TabDocument, limits: Option<&TabDocument>) -> Self {
        let mut graph = Self::default();
        graph.parse_world_path_info(info);
        if let Some(limits_doc) = limits {
            graph.parse_world_path_limits(limits_doc);
        }
        graph
    }

    /// Total number of map-scoped edges (`Type 1..=3`).
    pub fn map_edge_count(&self) -> usize {
        self.edges_by_source.values().map(Vec::len).sum()
    }

    /// Returns map-scoped outgoing edges for `source_map_id`.
    pub fn edges_from(&self, source_map_id: u16) -> &[WorldPathEdge] {
        self.edges_by_source
            .get(&source_map_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Returns all parsed global `WayOutRapid` (`Type 4`) edges.
    pub fn rapid_edges(&self) -> &[WorldPathEdge] {
        &self.rapid_edges
    }

    /// Returns all parsed global `WayOutScroll` (`Type 5`) edges.
    pub fn scroll_edges(&self) -> &[WorldPathEdge] {
        &self.scroll_edges
    }

    /// Returns the number of `(script_hash, target_map_id)` limit entries loaded.
    pub fn limit_entry_count(&self) -> usize {
        self.limits.len()
    }

    /// Locates the deterministic `(source_map_id, cell)` of the first `Npc` / `FactionNpc`
    /// edge whose NPC name satisfies `predicate`.
    pub fn find_npc_location_by(
        &self,
        mut predicate: impl FnMut(&str) -> bool,
    ) -> Option<(u16, (i32, i32))> {
        let mut best: Option<(u16, (i32, i32))> = None;
        for (&map_id, edges) in &self.edges_by_source {
            for edge in edges {
                let positions = match &edge.kind {
                    WorldPathEdgeKind::Npc { npc_positions, .. }
                    | WorldPathEdgeKind::FactionNpc { npc_positions, .. } => npc_positions,
                    _ => continue,
                };
                for (npc_name, cell) in positions {
                    if predicate(npc_name) {
                        let candidate = (map_id, *cell);
                        if best.is_none_or(|prev| candidate < prev) {
                            best = Some(candidate);
                        }
                    }
                }
            }
        }
        best
    }

    /// Evaluates `WorldPathLimits` for `(script_file, target_map_id)` at `player_level`.
    ///
    /// Matches `z_unpacked.exe` `0x006164d0..0x00616620`:
    /// - Missing limit rule => free (`Allowed { copper_cost: 0 }`).
    /// - Matching bracket with `copper_cost < 0` => `Blocked`.
    /// - Matching bracket with `copper_cost >= 0` => `Allowed { copper_cost }`.
    /// - Level above all configured `max_level` brackets => free (`Allowed { copper_cost: 0 }`).
    pub fn evaluate_limit(
        &self,
        script_file: &str,
        target_map_id: u16,
        player_level: u16,
    ) -> PathLimitDecision {
        let key = (hash_script_file(script_file), target_map_id);
        let Some(tiers) = self.limits.get(&key) else {
            return PathLimitDecision::Allowed { copper_cost: 0 };
        };

        for tier in tiers {
            if player_level <= tier.max_level {
                return if tier.copper_cost < 0 {
                    PathLimitDecision::Blocked
                } else {
                    PathLimitDecision::Allowed {
                        copper_cost: tier.copper_cost as u32,
                    }
                };
            }
        }

        PathLimitDecision::Allowed { copper_cost: 0 }
    }

    /// Evaluates whether `ctx` may traverse `edge`, returning its copper cost if eligible.
    pub fn edge_cost(&self, edge: &WorldPathEdge, ctx: &PlayerTravelContext) -> Option<u32> {
        match &edge.kind {
            WorldPathEdgeKind::FactionNpc {
                source_script_file, ..
            } => {
                edge.kind.sel_chain_for_faction(ctx.faction)?;
                self.check_script_limit(source_script_file, edge.target_map_id, ctx)
            }
            WorldPathEdgeKind::Npc {
                source_script_file, ..
            } => {
                edge.kind.sel_chain_for_faction(ctx.faction)?;
                self.check_script_limit(source_script_file, edge.target_map_id, ctx)
            }
            WorldPathEdgeKind::Trap {
                source_script_file, ..
            } => self.check_script_limit(source_script_file, edge.target_map_id, ctx),
            WorldPathEdgeKind::Rapid { .. } => ctx.allow_rapid.then_some(0),
            WorldPathEdgeKind::Scroll { scroll_gdp } => {
                ctx.available_scrolls.contains(scroll_gdp).then_some(0)
            }
        }
    }

    /// Computes the shortest eligible multi-map hop sequence from `from_map` to `to_map`.
    ///
    /// Uses Dijkstra with Pareto-dominance pruning on `(hop_count, total_copper)` so cumulative
    /// silver limits are respected across multi-hop paths without missing cheaper detours.
    /// Returns `Some(vec![])` when `from_map == to_map`, or `None` if no eligible route exists.
    pub fn plan_route(
        &self,
        from_map: u16,
        to_map: u16,
        ctx: &PlayerTravelContext,
    ) -> Option<Vec<WorldPathHop>> {
        if from_map == to_map {
            return Some(Vec::new());
        }

        #[derive(Debug, Clone)]
        struct SearchNode {
            map_id: u16,
            hop_count: u32,
            total_copper: u64,
            parent: Option<usize>,
            incoming_hop: Option<WorldPathHop>,
        }

        // Ordering key: (hop_count, total_copper, edge_priority, node_idx).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        struct QueueKey {
            hop_count: u32,
            total_copper: u64,
            tie_break: u32,
            node_idx: usize,
        }

        let mut nodes = vec![SearchNode {
            map_id: from_map,
            hop_count: 0,
            total_copper: 0,
            parent: None,
            incoming_hop: None,
        }];
        let mut heap = BinaryHeap::new();
        heap.push(Reverse(QueueKey {
            hop_count: 0,
            total_copper: 0,
            tie_break: 0,
            node_idx: 0,
        }));

        // Settled Pareto frontier per map: list of `(hop_count, total_copper)`.
        let mut settled: HashMap<u16, Vec<(u32, u64)>> = HashMap::new();

        while let Some(Reverse(key)) = heap.pop() {
            let (cur_map, cur_hops, cur_copper) = {
                let node = &nodes[key.node_idx];
                (node.map_id, node.hop_count, node.total_copper)
            };

            if is_dominated(settled.get(&cur_map), cur_hops, cur_copper) {
                continue;
            }
            settled
                .entry(cur_map)
                .or_default()
                .push((cur_hops, cur_copper));

            if cur_map == to_map {
                let mut hops = Vec::with_capacity(cur_hops as usize);
                let mut cursor = Some(key.node_idx);
                while let Some(idx) = cursor {
                    if let Some(hop) = nodes[idx].incoming_hop.clone() {
                        hops.push(hop);
                    }
                    cursor = nodes[idx].parent;
                }
                hops.reverse();
                return Some(hops);
            }

            let map_edges = self.edges_from(cur_map).iter();
            let scroll_edges = self.scroll_edges.iter();
            let rapid_edges = if ctx.allow_rapid {
                self.rapid_edges.as_slice()
            } else {
                &[]
            }
            .iter();

            for edge in map_edges.chain(scroll_edges).chain(rapid_edges) {
                if edge.target_map_id == cur_map {
                    continue;
                }
                let Some(edge_copper) = self.edge_cost(edge, ctx) else {
                    continue;
                };
                let next_copper = cur_copper.saturating_add(u64::from(edge_copper));
                if next_copper > ctx.silver {
                    continue;
                }
                let next_hops = cur_hops + 1;
                if is_dominated(settled.get(&edge.target_map_id), next_hops, next_copper) {
                    continue;
                }

                let next_idx = nodes.len();
                let next_tie = key
                    .tie_break
                    .saturating_add(edge_tie_break_weight(&edge.kind));
                nodes.push(SearchNode {
                    map_id: edge.target_map_id,
                    hop_count: next_hops,
                    total_copper: next_copper,
                    parent: Some(key.node_idx),
                    incoming_hop: Some(WorldPathHop {
                        from_map_id: cur_map,
                        to_map_id: edge.target_map_id,
                        copper_cost: edge_copper,
                        kind: edge.kind.clone(),
                    }),
                });
                heap.push(Reverse(QueueKey {
                    hop_count: next_hops,
                    total_copper: next_copper,
                    tie_break: next_tie,
                    node_idx: next_idx,
                }));
            }
        }

        None
    }

    fn check_script_limit(
        &self,
        script_file: &str,
        target_map_id: u16,
        ctx: &PlayerTravelContext,
    ) -> Option<u32> {
        match self.evaluate_limit(script_file, target_map_id, ctx.level) {
            PathLimitDecision::Blocked => None,
            PathLimitDecision::Allowed { copper_cost } => {
                if copper_cost > 0 && !ctx.allow_paid {
                    return None;
                }
                if u64::from(copper_cost) > ctx.silver {
                    return None;
                }
                Some(copper_cost)
            }
        }
    }

    fn parse_world_path_info(&mut self, doc: &TabDocument) {
        let Some(type_col) = doc.find_column("Type") else {
            return;
        };
        let Some(target_col) = doc.find_column("TargetMapId") else {
            return;
        };
        let source_col = doc.find_column("SourceMapId");
        let script_col = doc.find_column("SourceScriptFile");
        let scroll_col = doc.find_column("ScrollType");

        let pos_cols: [Option<usize>; MAX_NPC_SLOTS] =
            std::array::from_fn(|i| doc.find_column(&format!("Position_{i}")));
        let npc_cols: [Option<usize>; MAX_NPC_SLOTS] =
            std::array::from_fn(|i| doc.find_column(&format!("NpcName_{i}")));
        let sel_cols: [Option<usize>; MAX_SEL_CHAIN_SLOTS] =
            std::array::from_fn(|i| doc.find_column(&format!("SelIndexs_{i}")));

        for row in 0..doc.row_count() {
            let Some(edge_type) = doc.get_int(row, type_col) else {
                continue;
            };
            if !(1..=5).contains(&edge_type) {
                continue;
            }
            let Some(target_map_id) = doc
                .get_int(row, target_col)
                .filter(|&id| id > 0 && id <= i32::from(u16::MAX))
                .map(|id| id as u16)
            else {
                continue;
            };

            match edge_type {
                1 => {
                    let Some(source_map_id) = parse_positive_u16(doc, row, source_col) else {
                        continue;
                    };
                    let npc_positions = parse_npc_positions(doc, row, &npc_cols, &pos_cols);
                    if npc_positions.is_empty() {
                        continue;
                    }
                    let Some(source_script_file) = parse_nonempty_str(doc, row, script_col) else {
                        continue;
                    };
                    let sel_chains = parse_sel_chains(doc, row, &sel_cols);
                    self.edges_by_source
                        .entry(source_map_id)
                        .or_default()
                        .push(WorldPathEdge {
                            source_map_id: Some(source_map_id),
                            target_map_id,
                            kind: WorldPathEdgeKind::FactionNpc {
                                npc_positions,
                                sel_chains,
                                source_script_file,
                            },
                        });
                }
                2 => {
                    let Some(source_map_id) = parse_positive_u16(doc, row, source_col) else {
                        continue;
                    };
                    let npc_positions = parse_npc_positions(doc, row, &npc_cols, &pos_cols);
                    if npc_positions.is_empty() {
                        continue;
                    }
                    let sel_chains = parse_sel_chains(doc, row, &sel_cols);
                    if !sel_chains.iter().any(|chain| !chain.is_empty()) {
                        continue;
                    }
                    let Some(source_script_file) = parse_nonempty_str(doc, row, script_col) else {
                        continue;
                    };
                    self.edges_by_source
                        .entry(source_map_id)
                        .or_default()
                        .push(WorldPathEdge {
                            source_map_id: Some(source_map_id),
                            target_map_id,
                            kind: WorldPathEdgeKind::Npc {
                                npc_positions,
                                sel_chains,
                                source_script_file,
                            },
                        });
                }
                3 => {
                    let Some(source_map_id) = parse_positive_u16(doc, row, source_col) else {
                        continue;
                    };
                    let Some(src_cell) = pos_cols[0]
                        .and_then(|c| doc.get_str(row, c))
                        .and_then(parse_cell_pair)
                    else {
                        continue;
                    };
                    let Some(source_script_file) = parse_nonempty_str(doc, row, script_col) else {
                        continue;
                    };
                    self.edges_by_source
                        .entry(source_map_id)
                        .or_default()
                        .push(WorldPathEdge {
                            source_map_id: Some(source_map_id),
                            target_map_id,
                            kind: WorldPathEdgeKind::Trap {
                                src_cell,
                                source_script_file,
                            },
                        });
                }
                4 => {
                    let Some(src_cell) = pos_cols[0]
                        .and_then(|c| doc.get_str(row, c))
                        .and_then(parse_cell_pair)
                    else {
                        continue;
                    };
                    let sel_chain = sel_cols[0]
                        .and_then(|c| doc.get_str(row, c))
                        .map(parse_sel_chain)
                        .unwrap_or_default();
                    if sel_chain.is_empty() {
                        continue;
                    }
                    self.rapid_edges.push(WorldPathEdge {
                        source_map_id: None,
                        target_map_id,
                        kind: WorldPathEdgeKind::Rapid {
                            src_cell,
                            sel_chain,
                        },
                    });
                }
                5 => {
                    let Some(scroll_gdp) = scroll_col
                        .and_then(|c| doc.get_str(row, c))
                        .and_then(parse_scroll_gdp)
                    else {
                        continue;
                    };
                    self.scroll_edges.push(WorldPathEdge {
                        source_map_id: None,
                        target_map_id,
                        kind: WorldPathEdgeKind::Scroll { scroll_gdp },
                    });
                }
                _ => {}
            }
        }
    }

    fn parse_world_path_limits(&mut self, doc: &TabDocument) {
        let Some(scripts_col) = doc.find_column("ScriptFiles") else {
            return;
        };
        let Some(targets_col) = doc.find_column("TargetMapIds") else {
            return;
        };

        let mut limit_cols: Vec<(usize, usize)> = doc
            .column_names()
            .iter()
            .enumerate()
            .filter_map(|(col_idx, name)| {
                let suffix = name.strip_prefix("Limit_")?;
                let slot = suffix.parse::<usize>().ok()?;
                Some((slot, col_idx))
            })
            .collect();
        limit_cols.sort_by_key(|&(slot, _)| slot);

        for row in 0..doc.row_count() {
            let scripts_raw = doc.get_str(row, scripts_col).unwrap_or("").trim();
            let targets_raw = doc.get_str(row, targets_col).unwrap_or("").trim();
            if scripts_raw.is_empty() || targets_raw.is_empty() {
                continue;
            }

            let target_ids: Vec<u16> = targets_raw
                .split(';')
                .filter_map(|tok| {
                    let id = tok.trim().parse::<i32>().ok()?;
                    (id > 0 && id <= i32::from(u16::MAX)).then_some(id as u16)
                })
                .collect();
            if target_ids.is_empty() {
                continue;
            }

            let mut tiers = Vec::with_capacity(limit_cols.len());
            let mut prev_max_level: u16 = 0;
            for &(_, col_idx) in &limit_cols {
                let raw = doc.get_str(row, col_idx).unwrap_or("").trim();
                if raw.is_empty() {
                    break;
                }
                let Some((max_level, copper_cost)) = parse_limit_tier(raw) else {
                    break;
                };
                if max_level == 0 || (prev_max_level > 0 && max_level <= prev_max_level) {
                    break;
                }
                prev_max_level = max_level;
                tiers.push(PathLimitTier {
                    max_level,
                    copper_cost,
                });
            }

            if tiers.is_empty() {
                continue;
            }

            for script_tok in scripts_raw.split(';') {
                let script = script_tok.trim();
                if script.is_empty() {
                    continue;
                }
                let script_hash = hash_script_file(script);
                for &target_map_id in &target_ids {
                    self.limits
                        .insert((script_hash, target_map_id), tiers.clone());
                }
            }
        }
    }
}

fn edge_tie_break_weight(kind: &WorldPathEdgeKind) -> u32 {
    match kind {
        WorldPathEdgeKind::Trap { .. } => 1,
        WorldPathEdgeKind::Npc { .. } | WorldPathEdgeKind::FactionNpc { .. } => 2,
        WorldPathEdgeKind::Rapid { .. } => 3,
        WorldPathEdgeKind::Scroll { .. } => 4,
    }
}

fn is_dominated(frontier: Option<&Vec<(u32, u64)>>, hops: u32, copper: u64) -> bool {
    frontier.is_some_and(|entries| {
        entries
            .iter()
            .any(|&(prev_hops, prev_copper)| prev_hops <= hops && prev_copper <= copper)
    })
}

fn hash_script_file(script_file: &str) -> u32 {
    hash_file_name(script_file.trim())
}

fn parse_positive_u16(doc: &TabDocument, row: usize, col: Option<usize>) -> Option<u16> {
    let val = doc.get_int(row, col?)?;
    (val > 0 && val <= i32::from(u16::MAX)).then_some(val as u16)
}

fn parse_nonempty_str(doc: &TabDocument, row: usize, col: Option<usize>) -> Option<String> {
    let s = doc.get_str(row, col?)?.trim();
    (!s.is_empty()).then(|| s.to_string())
}

fn parse_cell_pair(raw: &str) -> Option<(i32, i32)> {
    let mut parts = raw.trim().split(';').filter(|s| !s.trim().is_empty());
    let x = parts.next()?.trim().parse::<i32>().ok()?;
    let y = parts.next()?.trim().parse::<i32>().ok()?;
    (x > 0 && y > 0).then_some((x, y))
}

fn parse_npc_positions(
    doc: &TabDocument,
    row: usize,
    npc_cols: &[Option<usize>; MAX_NPC_SLOTS],
    pos_cols: &[Option<usize>; MAX_NPC_SLOTS],
) -> Vec<(String, (i32, i32))> {
    let mut out = Vec::new();
    for i in 0..MAX_NPC_SLOTS {
        let Some(pos) = pos_cols[i]
            .and_then(|c| doc.get_str(row, c))
            .and_then(parse_cell_pair)
        else {
            continue;
        };
        let Some(name) = parse_nonempty_str(doc, row, npc_cols[i]) else {
            continue;
        };
        out.push((name, pos));
    }
    out
}

fn parse_sel_chain(raw: &str) -> Vec<u32> {
    raw.trim()
        .split(';')
        .filter_map(|tok| {
            let v = tok.trim().parse::<i32>().ok()?;
            (v > 0).then_some(v as u32)
        })
        .collect()
}

fn parse_sel_chains(
    doc: &TabDocument,
    row: usize,
    sel_cols: &[Option<usize>; MAX_SEL_CHAIN_SLOTS],
) -> Vec<Vec<u32>> {
    let mut chains: Vec<Vec<u32>> = sel_cols
        .iter()
        .map(|&col| {
            col.and_then(|c| doc.get_str(row, c))
                .map(parse_sel_chain)
                .unwrap_or_default()
        })
        .collect();
    while chains.last().is_some_and(Vec::is_empty) {
        chains.pop();
    }
    chains
}

fn parse_scroll_gdp(raw: &str) -> Option<(u16, u16, u16)> {
    let mut parts = raw.trim().split(';').filter(|s| !s.trim().is_empty());
    let g = parts.next()?.trim().parse::<u16>().ok()?;
    let d = parts.next()?.trim().parse::<u16>().ok()?;
    let p = parts.next()?.trim().parse::<u16>().ok()?;
    Some((g, d, p))
}

fn parse_limit_tier(raw: &str) -> Option<(u16, i32)> {
    // Shipped WorldPathLimits.txt row 0 uses a comma (`29,0`) instead of `;`.
    let mut parts = raw
        .trim()
        .split([';', ','])
        .filter(|s| !s.trim().is_empty());
    let max_level = parts.next()?.trim().parse::<u16>().ok()?;
    let copper_cost = parts.next()?.trim().parse::<i32>().ok()?;
    Some((max_level, copper_cost))
}
