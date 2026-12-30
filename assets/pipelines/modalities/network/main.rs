//! NetworkTopology — Pipeline #123
//!
//! Logical and physical network topology analysis: host discovery, service
//! mapping, flow analysis, subnet structure, routing, BGP/routing protocols,
//! inter-service communication graphs, SDN overlays, and network-level
//! vulnerability/resilience mapping.
//!
//! DISTINCT FROM:
//!   - Electromagnetic (118): RF physical layer. Network Topology is the
//!     LOGICAL layer (L2/L3/L4+) — what connects to what, how packets flow.
//!     EM tells you what frequencies are occupied; Network tells you what
//!     services are running and how they communicate.
//!   - Code (101): application-level code. Network is infrastructure-level
//!     connectivity regardless of what code runs on hosts.
//!
//! CROSS-LINKS:
//!   101 (Code)    → services map to code implementations
//!   109 (3D)      → physical network placed in 3D building/campus space
//!   117 (Geo)     → network nodes geo-referenced (ISP/internet topology)
//!   118 (EM)      → RF as physical layer of wireless network
//!   122 (Control) → network control plane feeds control systems
//!   124 (Radar)   → radar data transport networks
//!
//! STORAGE: ZSEI containers under /Modalities/NetworkTopology/

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;

#[path = "../../shared/source_graph.rs"]
mod source_graph; // 2026-12-13: edit the file on the graph
mod cidr;    // 2026-12-16: subnet membership by longest prefix
mod pcap;    // 2026-12-03: native pcap / pcapng reader
mod files;     // 2026-12-14: Nmap XML, NetFlow / IPFIX, Zeek conn.log, `ip neigh`
#[path = "../../shared/xml.rs"]
mod xml;
mod links; // 2026-12-17: LLDP / CDP / traceroute link readers and topology classification
mod netconf; // 2026-12-02: native readers for `ip route`, `iptables-save`, `lldpctl -f keyvalue`
mod mrt;      // 2026-12-03: native MRT (RFC 6396) routing-table reader
#[path = "../../shared/not_stated.rs"]
mod not_stated; // 2026-12-16: a value the source did not state is absent, and the text says so
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/link_handler.rs"]
mod link_handler;

#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // 2026-12-16: the one vote primitive
#[path = "../../shared/judge.rs"]
mod judge; // 2026-12-16: model-proposed relations and labels are voted on
#[path = "../../shared/graph_enrich.rs"]
mod graph_enrich; // the judged pass of a two-pass graph (2026-12-18): keep the creation, merge the rebuilt graph
#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations;

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
#[path = "../../shared/stream_ui.rs"]
mod stream_ui;   // 2026-11-26: StreamToUI streams the stored graph through the host node-event bridge
#[path = "../../shared/llm_review.rs"]
mod llm_review;   // 2026-11-27: model replies that cannot be read are captured for review

#[path = "../../shared/window_batch.rs"]
mod window_batch; // E9: batches sized to the reading model window
#[path = "../../shared/capture.rs"]
mod capture;
mod edgelist;   // 2026-11-27: native generic graph reader (GML / JSON / text edge lists; replaces graph-mcp net.py)

// ─────────────────────────────────────────────────────────────────────────────
// INPUT TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum NetworkModalityAction {
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    /// Analyze a network topology from captured/configured data
    Analyze {
        data: NetworkDataSource,
        discover_hosts: bool,
        map_services: bool,
        analyze_flows: bool,
        detect_anomalies: bool,
        compute_resilience: bool,
    },
    /// Create graph from analysis result
    CreateGraph {
        analysis: NetworkAnalysisResult,
        project_id: u64,
        /// 2026-12-16: ask the model for host classes and security zones (each voted on); default false: no model call is made
        #[serde(default)]
        judge: bool,
    },
    /// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The structural `CreateGraph` commits with no vote; this pass rebuilds the graph with the
    /// judge on under the same id and merges it into the stored one (shared/graph_enrich.rs). `judge: false` votes nothing; the kept input stays.
    EnrichGraph {
        graph_id: u64,
        #[serde(default)]
        judge: bool,
    },
    /// Update graph with new scan/flow data
    UpdateGraph {
        graph_id: u64,
        updates: Vec<NetworkUpdate>,
        project_id: u64,
    },
    /// Discover hosts and services on a network
    DiscoverNetwork {
        target: NetworkTarget,
        scan_type: ScanType,
        port_range: Option<PortRange>,
        timeout_ms: u32,
    },
    /// Analyze packet capture for flow-level view
    AnalyzeCapture {
        pcap_path: String,
        flow_timeout_sec: u32,
        layer_depth: u8,            // 2=Ethernet, 3=IP, 4=TCP/UDP, 7=App
    },
    /// Map BGP/routing topology from routing tables / looking glass
    AnalyzeRoutingTopology {
        routing_data: RoutingDataSource,
        include_as_paths: bool,
    },
    /// Compute network resilience metrics
    ComputeResilience {
        graph_id: u64,
        metrics: Vec<ResilienceMetric>,
    },
    /// Find shortest/critical paths between nodes. 2026-12-11: `metric`, `requested_paths`, `stretch_factor` and
    /// `directed` are new and optional (`#[serde(default)]`), so an input that states none still parses and every
    /// default the method falls back to is named in the output. `path_type` is the request label; the computation
    /// reported is the same for every variant (shortest path, loopless alternatives, redundancy, criticality),
    /// with one difference by label: `AllPaths` with no `requested_paths` enumerates EVERY loopless path until
    /// none is left (2026-12-12; the depth-8 search this label once had is superseded, kept, not removed).
    PathAnalysis {
        graph_id: u64,
        source_node_id: u64,
        target_node_id: u64,
        path_type: PathType,
        /// Cost per link: "hops" (the default: 1 per link), "weight" (the stored edge weight) or
        /// "avg_latency_ms" (the latency an edge's `properties` state; a link without one is unusable, reported).
        #[serde(default)] metric: Option<String>,
        /// How many loopless paths Yen's algorithm reports. Absent → the method's 3, named in the output.
        #[serde(default)] requested_paths: Option<usize>,
        /// An alternative counts as redundant when a link- or node-disjoint one costs at most best_cost × this.
        /// Absent → the method's 1.5, named in the output.
        #[serde(default)] stretch_factor: Option<f64>,
        /// The stored graph is walked undirected unless this is Some(true).
        #[serde(default)] directed: Option<bool>,
    },
    /// Detect topology anomalies (new hosts, unexpected flows, changes)
    DetectAnomalies {
        graph_id: u64,
        baseline_graph_id: Option<u64>,
        anomaly_types: Vec<AnomalyType>,
    },
    /// Segment network into logical zones
    SegmentNetwork {
        graph_id: u64,
        method: SegmentationMethod,
        /// 2026-12-16: judge each segment's TYPE (strength-N yes/no on a declared pick; the host sets it). Without it the type stays Unknown.
        #[serde(default)]
        judge: bool,
    },
    QueryGraph { graph_id: u64, query: NetworkGraphQuery },
    /// 2026-12-17: neighbour tables (and traceroutes) of several devices read into ONE link graph, with the topology type computed from the physical links they state (links.rs). `files` = (path, format, device the table was taken on).
    ReadLinks { files: Vec<LinkFile>, project_id: u64 },
    /// 2026-11-27 (EDITED, compiles, unit tests pass 2026-12-14): read a generic graph file (GML / JSON / text edge list) natively — nodes with degree and
    /// component, edges with multiplicity and self-loops kept (edgelist.rs). Read-only: no graph is stored by this action.
    ReadEdgeList { path: String },
    GetGraph { graph_id: u64 },
    TriggerSemanticHook { graph_id: u64, hook: NetworkSemanticHook },
    ExportProduct { graph_id: u64, format: NetworkExportFormat },
    StreamToUI { graph_id: u64, session_id: String, display_mode: NetworkDisplayMode },
    /// 2026-12-02: NATIVE config read → graph. `format`: `ip_route` | `iptables_save` | `lldp_keyvalue` | `resolv_conf` (this host ResolvedBy each nameserver) | `ip_tunnel` (this host TunneledThrough each fixed remote endpoint). Only stated rows become edges: a route with a next hop → destination subnet
    /// RoutedThrough that router; a connected route with `src` → this host InSubnet it; a DROP / REJECT rule with a source (or destination) → that endpoint BlockedBy this host's
    /// firewall; an ACCEPT rule → FirewalledBy (controlled by it); an LLDP neighbour → this host ConnectedViaSwitch it (the interface and remote port on the edge). Rows the reader
    /// cannot model are listed in `query_result.unread`. The dump names no local host: the node is "this host (where the output was taken)" unless `host_name` is given.
    ReadNetworkConfig { path: String, format: String, project_id: u64, #[serde(default)] host_name: Option<String> },
    HeadlessProcess { graph_id: u64, operations: Vec<NetworkOperation> },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NetworkDataSource {
    /// nmap XML output
    NmapXML { file_path: String },
    /// PCAP / network capture
    PcapFile { file_path: String, link_type: LinkType },
    /// NetFlow / IPFIX export
    NetFlowFile { file_path: String, format: FlowFormat },
    /// SNMP walk results
    SNMPWalk { file_path: String, community: Option<String> },
    /// BGP routing table dump (MRT format or text)
    BGPDump { file_path: String, format: BGPFormat },
    /// Cloud provider network config (AWS VPC, Azure VNet, GCP)
    CloudTopology { provider: CloudProvider, config_path: String },
    /// Kubernetes network config / service mesh
    KubernetesTopology { kubeconfig_path: Option<String>, namespace: Option<String> },
    /// LLDP / CDP neighbor table
    LLDPNeighbors { file_path: String },
    /// Zeek/Bro log directory
    ZeekLogs { log_dir: String },
    /// Firewall rule set
    FirewallRules { file_path: String, format: FirewallFormat },
    /// SDN controller topology (ONOS, OpenDaylight, etc.)
    SDNController { endpoint: String, controller_type: SDNControllerType },
    /// IPv6 neighbor discovery
    IPv6Neighbors { file_path: String },
    /// Live capture / streaming from network tap
    LiveCapture { interface: String, filter: Option<String> },
    /// Multi-source composite
    MultiSource { sources: Vec<NetworkDataSource>, merge_strategy: MergeStrategy },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkFile { pub path: String, pub format: String, #[serde(default)] pub device: Option<String> }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LinkType { Ethernet, WiFi, Loopback, PPP, VLAN, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FlowFormat { NetFlow_v5, NetFlow_v9, IPFIX, sFlow, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BGPFormat { MRT, TextDump, GoBGP_JSON, OpenBGPD, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CloudProvider { AWS, Azure, GCP, OracleCloud, Cloudflare, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FirewallFormat { iptables, nftables, PF, Cisco_ACL, FortiGate, PaloAlto, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SDNControllerType { ONOS, OpenDaylight, Ryu, Floodlight, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MergeStrategy { Union, Intersection, PriorityFirst, TimestampLatest }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ScanType { Ping, SYN, UDP, Full_Connect, Version_Detection, OS_Detection, Script_Scan, Stealth }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortRange { pub start: u16, pub end: u16 }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PathType { Shortest, AllPaths, CriticalPath, RedundantPaths }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ResilienceMetric { NodeConnectivity, EdgeConnectivity, Diameter, AveragePathLength, ClusteringCoefficient, BetweennessCentrality, VulnerableNodes }
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub enum AnomalyType { #[default] NewHost, NewService, UnusualFlow, PortScan, BandwidthAnomaly, RoutingChange, TopologyChange }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SegmentationMethod { VLAN, Subnet, ServiceGroup, SecurityZone, Community_Detection, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkTarget {
    pub cidr: Option<String>,           // e.g., "192.168.1.0/24"
    pub host_list: Vec<String>,
    pub exclude_list: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RoutingDataSource {
    BGP_Table { file_path: String, format: BGPFormat },
    OSPF_LSDB { file_path: String },
    ISIS_LSDB { file_path: String },
    StaticRoutes { file_path: String },
    LookingGlass { endpoint: String },
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NetworkAnalysisResult {
    pub analysis_id: u64,
    pub source_description: String,
    pub capture_timestamp: f64,

    // HOST INVENTORY
    pub hosts: Vec<NetworkHost>,
    pub subnets: Vec<Subnet>,

    // NETWORK DEVICES
    pub routers: Vec<Router>,
    pub switches: Vec<Switch>,
    pub firewalls: Vec<FirewallDevice>,
    pub load_balancers: Vec<LoadBalancer>,
    pub wireless_aps: Vec<WirelessAP>,

    // SERVICES
    pub services: Vec<NetworkService>,
    pub service_dependencies: Vec<ServiceDependency>,

    // FLOWS
    pub flow_paths: Vec<FlowPath>,
    pub top_talkers: Vec<TopTalker>,
    pub protocol_distribution: Vec<ProtocolStat>,

    // ROUTING
    pub routing_entries: Vec<RoutingEntry>,
    /// 2026-12-03: inner address pairs a capture saw inside a tunnel between two outer addresses
    #[serde(default)]
    pub encapsulations: Vec<Encapsulation>,
    pub as_paths: Vec<ASPath>,
    pub bgp_peers: Vec<BGPPeer>,

    // SEGMENTATION
    pub vlans: Vec<VLAN>,
    pub security_zones: Vec<SecurityZone>,
    pub network_segments: Vec<NetworkSegment>,

    // TOPOLOGY METRICS
    pub total_host_count: u32,
    pub total_service_count: u32,
    pub total_flow_count: u32,
    pub topology_type: TopologyType,
    pub resilience_metrics: Option<ResilienceMetrics>,

    // ANOMALIES
    pub anomalies: Vec<NetworkAnomaly>,

    // CLOUD / OVERLAY
    pub cloud_vpcs: Vec<CloudVPC>,
    pub overlay_networks: Vec<OverlayNetwork>,
    pub kubernetes_services: Vec<K8sService>,

    // METADATA
    pub capture_duration_sec: f32,
    pub total_bytes_captured: u64,
    pub processing_notes: Vec<String>,
}

// ── HOST / DEVICE TYPES ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NetworkHost {
    pub host_id: u64,
    pub ip_addresses: Vec<String>,
    pub mac_address: Option<String>,
    pub hostname: Option<String>,
    pub fqdn: Option<String>,
    pub os_guess: Option<OSFingerprint>,
    pub open_ports: Vec<OpenPort>,
    pub host_type: HostType,
    pub uptime_sec: Option<u64>,
    pub last_seen: f64,
    pub geo_location: Option<[f64; 2]>,      // lat, lon (for internet topology)
    pub asn: Option<u32>,
    pub org: Option<String>,
    pub tags: Vec<String>,
    pub is_internal: bool,
    pub criticality: HostCriticality,
    pub subnet_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OSFingerprint {
    pub os_family: String,              // "Linux", "Windows", "FreeBSD", "Cisco IOS", etc.
    pub os_version: Option<String>,
    pub cpe: Option<String>,            // Common Platform Enumeration
    pub method: String,                 // "nmap-tcp", "p0f", "DHCP", "configured"
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OpenPort {
    pub port: u16,
    pub protocol: TransportProtocol,
    pub state: PortState,
    pub service_name: Option<String>,
    pub service_version: Option<String>,
    pub banner: Option<String>,
    pub vulnerability_hints: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum TransportProtocol { #[default] TCP, UDP, SCTP, DCCP, ICMP }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
/// 2026-12-16: `Unknown` (not stated) is now the default: the default used to be `Open`, which claimed a state nobody stated; `ClosedFiltered` is nmap's own `closed|filtered`
pub enum PortState { Open, Closed, Filtered, OpenFiltered, ClosedFiltered, Unfiltered, #[default] Unknown }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum HostType { #[default] Unknown, Server, Workstation, Router, Switch, Firewall, Printer, IoT, Phone, Tablet, LoadBalancer, Hypervisor, Container, VirtualMachine, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum HostCriticality { #[default] Unknown, Low, Medium, High, Critical }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Subnet {
    pub subnet_id: u64,
    pub cidr: String,
    pub gateway: Option<String>,
    pub vlan_id: Option<u16>,
    pub name: Option<String>,
    pub host_count: u32,
    pub security_zone_id: Option<u64>,
    pub is_dmz: bool,
    pub ip_version: IPVersion,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum IPVersion { #[default] IPv4, IPv6, DualStack }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Router {
    pub router_id: u64,
    pub host_id: u64,
    pub routing_protocols: Vec<RoutingProtocol>,
    pub interface_count: u32,
    pub bgp_as: Option<u32>,
    pub connected_subnets: Vec<String>,
    pub forwarding_table_size: Option<u32>,
    pub vendor: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RoutingProtocol { #[default] Static, OSPF, OSPFv3, IS_IS, BGP, EIGRP, RIP, RIPng, MPLS_LDP, MPLS_RSVP }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Switch {
    pub switch_id: u64,
    pub host_id: u64,
    pub port_count: u32,
    pub vlan_count: u32,
    pub spanning_tree_role: Option<String>,
    pub vendor: Option<String>, pub model: Option<String>,
    pub is_l3: bool,
    pub stacking_group: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FirewallDevice {
    pub fw_id: u64,
    pub host_id: u64,
    pub rule_count: u32,
    pub vendor: Option<String>, pub model: Option<String>,
    pub inspection_type: Vec<FirewallInspectionType>,
    pub protected_zones: Vec<u64>,
    pub nat_rules: u32,
    pub vpn_tunnels: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum FirewallInspectionType { #[default] Stateful, Stateless, DPI, AppAware, TLS_Inspection }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LoadBalancer {
    pub lb_id: u64,
    pub host_id: u64,
    pub algorithm: LBAlgorithm,
    pub virtual_ips: Vec<String>,
    pub backend_pool_size: u32,
    pub protocol: Vec<String>,
    pub health_check_type: Option<String>,
    pub vendor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum LBAlgorithm { #[default] RoundRobin, LeastConnections, IPHash, WeightedRR, ECMP, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WirelessAP {
    pub ap_id: u64,
    pub host_id: u64,
    pub ssids: Vec<String>,
    pub channel_2_4ghz: Option<u8>,
    pub channel_5ghz: Option<u8>,
    pub channel_6ghz: Option<u8>,
    pub security: Vec<WirelessSecurity>,
    pub client_count: u32,
    pub vendor: Option<String>,
    pub location: Option<[f64; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum WirelessSecurity { #[default] Open, WEP, WPA, WPA2_Personal, WPA2_Enterprise, WPA3, Custom(String) }

// ── SERVICE TYPES ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NetworkService {
    pub service_id: u64,
    pub host_id: u64,
    pub name: String,
    pub port: u16,
    pub protocol: TransportProtocol,
    pub application_protocol: ApplicationProtocol,
    pub version: Option<String>,
    pub is_exposed_externally: bool,
    pub upstream_services: Vec<u64>,
    pub downstream_services: Vec<u64>,
    pub tls_enabled: bool,
    pub auth_required: bool,
    pub health_status: ServiceHealthStatus,
    pub avg_response_ms: Option<f32>,
    pub request_rate_per_sec: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ApplicationProtocol {
    #[default] Unknown,
    HTTP, HTTPS, HTTP2, HTTP3, gRPC, WebSocket,
    SSH, Telnet, FTP, SFTP, FTPS,
    SMTP, IMAP, POP3, LMTP,
    DNS, MDNS, LLMNR,
    SNMP, SYSLOG, NTP,
    LDAP, LDAPS, Kerberos, RADIUS,
    RDP, VNC, X11,
    MySQL, PostgreSQL, MongoDB, Redis, Cassandra, Elasticsearch,
    Kafka, RabbitMQ, MQTT, AMQP,
    NFS, SMB, iSCSI,
    Kubernetes_API, Docker_API, gRPC_Health,
    OSPF, BGP, EIGRP, SNMP_Trap,
    IPSec, OpenVPN, WireGuard,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ServiceHealthStatus { #[default] Unknown, Healthy, Degraded, Unhealthy, Unreachable }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ServiceDependency {
    pub dep_id: u64,
    pub upstream_service_id: u64,
    pub downstream_service_id: u64,
    pub dependency_type: ServiceDependencyType,
    pub is_critical: bool,
    pub avg_latency_ms: Option<f32>,
    pub call_rate_per_sec: Option<f32>,
    pub error_rate: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ServiceDependencyType {
    #[default] SynchronousHTTP, SynchronousgRPC, AsynchronousQueue, DatabaseRead,
    DatabaseWrite, CacheRead, CacheWrite, DNS_Resolution, Authentication, Custom(String),
}

// ── FLOW TYPES ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FlowPath {
    pub flow_id: u64,
    pub src_ip: String, pub dst_ip: String,
    pub src_port: Option<u16>, pub dst_port: Option<u16>,
    pub protocol: TransportProtocol,
    pub application_protocol: Option<ApplicationProtocol>,
    pub bytes: u64, pub packets: u64,
    pub duration_sec: f32,
    pub start_time: f64, pub end_time: f64,
    pub hops: Vec<String>,              // IP addresses along path
    pub flags: Vec<TCPFlag>,
    pub is_encrypted: bool,
    pub flow_direction: FlowDirection,
    pub anomaly_score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum TCPFlag { #[default] SYN, ACK, FIN, RST, PSH, URG, ECE, CWR }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum FlowDirection { #[default] Inbound, Outbound, Lateral, Internal, External }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TopTalker {
    pub talker_id: u64,
    pub ip_address: String,
    pub total_bytes: u64, pub total_packets: u64,
    pub total_flows: u32,
    pub top_destinations: Vec<String>,
    pub top_protocols: Vec<String>,
    pub bytes_in: u64, pub bytes_out: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProtocolStat {
    pub protocol: String,
    pub flow_count: u32,
    pub byte_count: u64,
    pub packet_count: u64,
    pub fraction_of_total: f32,
}

// ── ROUTING TYPES ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Encapsulation {
    pub kind: String,
    pub outer_src: String,
    pub outer_dst: String,
    pub inner_src: String,
    pub inner_dst: String,
    pub packets: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RoutingEntry {
    pub entry_id: u64,
    pub prefix: String,
    pub next_hop: String,
    /// 2026-12-03: absent when the source leaves it blank (a blank is not a metric of 0)
    #[serde(default)]
    pub metric: Option<u32>,
    pub protocol: RoutingProtocol,
    pub origin_router_id: Option<u64>,
    pub age_sec: Option<u32>,
    pub is_best: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ASPath {
    pub path_id: u64,
    pub prefix: String,
    pub as_sequence: Vec<u32>,          // ordered list of ASNs
    pub origin_as: u32,
    pub next_hop_ip: String,
    pub local_preference: Option<u32>,
    pub med: Option<u32>,
    pub communities: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BGPPeer {
    pub peer_id: u64,
    pub local_ip: String, pub peer_ip: String,
    pub local_as: u32, pub peer_as: u32,
    pub state: BGPSessionState,
    pub prefixes_received: u32,
    pub prefixes_sent: u32,
    pub uptime_sec: u64,
    pub session_type: BGPSessionType,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BGPSessionState { #[default] Established, Active, Idle, Connect, OpenSent, OpenConfirm }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BGPSessionType { #[default] EBGP, IBGP, RouteReflector, Confederation }

// ── SEGMENTATION / ZONE TYPES ──────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VLAN {
    pub vlan_id: u16,
    pub name: Option<String>,
    pub subnet_ids: Vec<u64>,
    pub host_count: u32,
    pub tagged_ports: Vec<String>,
    pub untagged_ports: Vec<String>,
    pub is_management: bool,
    pub is_voice: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SecurityZone {
    pub zone_id: u64,
    pub name: String,
    pub trust_level: TrustLevel,
    pub subnet_ids: Vec<u64>,
    pub host_ids: Vec<u64>,
    pub inbound_policies: Vec<String>,
    pub outbound_policies: Vec<String>,
    pub is_dmz: bool,
    pub is_internet_facing: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum TrustLevel { #[default] Unknown, Untrusted, Restricted, Internal, Trusted, Management }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NetworkSegment {
    pub segment_id: u64,
    pub name: String,
    pub segment_type: SegmentType,
    pub host_count: u32,
    pub service_count: u32,
    pub boundary_devices: Vec<u64>,     // routers/firewalls at segment boundary
    pub is_isolated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SegmentType { #[default] Unknown, Corporate, Guest, IoT, OT, DMZ, Management, Cloud, Custom(String) }

// ── TOPOLOGY / RESILIENCE ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum TopologyType { #[default] Unknown, Bus, Star, Ring, Mesh, FullMesh, PartialMesh, Tree, Hybrid, FatTree, SpineLeaf, Point_to_Point }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ResilienceMetrics {
    pub node_connectivity: u32,         // min nodes to disconnect graph
    pub edge_connectivity: u32,         // min edges to disconnect graph
    pub diameter: u32,                  // longest shortest path
    pub avg_path_length: f64,
    pub clustering_coefficient: f64,
    pub betweenness_centrality_top: Vec<(u64, f64)>,  // (node_id, score)
    pub single_points_of_failure: Vec<u64>,
    pub redundant_path_count: HashMap<String, u32>,   // "src→dst" → count
}

// ── ANOMALY TYPES ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NetworkAnomaly {
    pub anomaly_id: u64,
    pub anomaly_type: AnomalyType,
    pub description: String,
    pub affected_host_ids: Vec<u64>,
    pub affected_service_ids: Vec<u64>,
    pub severity: AnomalySeverity,
    pub detected_at: f64,
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum AnomalySeverity { #[default] Info, Low, Medium, High, Critical }

// ── CLOUD / OVERLAY / K8s ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CloudVPC {
    pub vpc_id: u64,
    pub cloud_provider: String,
    pub vpc_identifier: String,
    pub region: String,
    pub cidr_blocks: Vec<String>,
    pub subnet_count: u32,
    pub host_count: u32,
    pub has_internet_gateway: bool,
    pub peering_connections: Vec<String>,
    pub security_group_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OverlayNetwork {
    pub overlay_id: u64,
    pub overlay_type: OverlayType,
    pub name: String,
    pub underlay_host_count: u32,
    pub virtual_node_count: u32,
    pub encapsulation: EncapsulationType,
    pub control_plane: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum OverlayType { #[default] Unknown, VXLAN, GENEVE, GRE, IPinIP, WireGuard, OpenVPN, ServiceMesh }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EncapsulationType { #[default] Unknown, VXLAN, GENEVE, GRE, IPIP, MPLS, TLS }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct K8sService {
    pub service_id: u64,
    pub namespace: String,
    pub name: String,
    pub service_type: K8sServiceType,
    pub cluster_ip: Option<String>,
    pub external_ip: Option<String>,
    pub ports: Vec<K8sPort>,
    pub selector_labels: HashMap<String, String>,
    pub pod_count: u32,
    pub endpoint_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum K8sServiceType { #[default] ClusterIP, NodePort, LoadBalancer, ExternalName, Headless }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct K8sPort { pub name: Option<String>, pub port: u16, pub target_port: u16, pub protocol: TransportProtocol }

// ── NETWORK UPDATE ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NetworkUpdate {
    AddHost { host: NetworkHost },
    RemoveHost { host_ip: String },
    UpdateHostStatus { host_id: u64, new_type: HostType, criticality: HostCriticality },
    AddService { service: NetworkService },
    RemoveService { service_id: u64 },
    AddFlow { flow: FlowPath },
    UpdateSecurityZone { zone_id: u64, trust_level: TrustLevel },
    AddAnomaly { anomaly: NetworkAnomaly },
    UpdateRoutingEntry { entry: RoutingEntry },
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum NetworkNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] NetworkScene,            // root
    // HOSTS / DEVICES
    HostNode, RouterNode, SwitchNode, FirewallNode, LoadBalancerNode, WirelessAPNode,
    // NETWORK STRUCTURE
    SubnetNode, VLANNode, SecurityZoneNode, NetworkSegmentNode,
    // SERVICES
    ServiceNode, ServiceDependencyNode,
    // FLOWS
    FlowPathNode, TopTalkerNode,
    // ROUTING
    RoutingEntryNode, ASPathNode, BGPPeerNode,
    // CLOUD / OVERLAY
    CloudVPCNode, OverlayNetworkNode, K8sServiceNode,
    // ANOMALY
    AnomalyNode,
    // CROSS-MODAL
    CrossModalRef,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NetworkGraphNode {
    pub node_id: u64,
    pub node_type: NetworkNodeType,
    pub content: String,

    // NETWORK-SPECIFIC
    pub ip_address: Option<String>,
    pub port: Option<u16>,
    pub asn: Option<u32>,
    pub cidr: Option<String>,
    pub host_type: Option<String>,
    pub protocol: Option<String>,
    pub bytes: Option<u64>,
    pub geo_location: Option<[f64; 2]>,
    pub is_internal: Option<bool>,
    pub criticality: Option<String>,
    pub service_name: Option<String>,
    pub health_status: Option<String>,

    // UNIVERSAL NODE FIELDS
    pub provisional: bool,
    pub provisional_status: ProvisionalStatus,
    pub materialized_path: Option<String>,
    pub created_by_step: Option<u32>,
    pub updated_by_step: Option<u32>,
    pub version: u32,
    pub version_notes: Vec<VersionNote>,
    pub keywords: Vec<String>,
    pub embedding_hint: Option<String>,
    pub hotness_score: f32,
    pub source_chunk_index: Option<u32>,
    pub source_start_char: Option<usize>,
    pub source_end_char: Option<usize>,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH EDGE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum NetworkEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, Precedes, PartOf,

    // ── NETWORK-SPECIFIC ──
    TopologicallyConnected,     // layer 1/2/3 physical/logical connection
    TransmitsTo,                // flow from A to B
    RoutedThrough,              // traffic routed through a device
    ConnectedViaSwitch,         // hosts connected through same switch
    ConnectedViaRouter,         // networks connected via router
    FirewalledBy,               // traffic controlled by firewall
    LoadBalancedBy,             // service fronted by load balancer
    InSubnet,                   // host is in subnet
    InVLAN,                     // host/subnet is in VLAN
    InSecurityZone,             // host/subnet in security zone
    BGPPeersWith,               // BGP session between routers
    AdvertisesPrefix,           // router advertises routing prefix
    ServesOver,                 // service runs on host:port
    DependsOnService,           // service depends on another service
    ResolvedBy,                 // hostname resolved by DNS service
    AuthenticatedBy,            // service auth via auth service
    ForwardedBy,                // flow forwarded through hop
    TunneledThrough,            // traffic tunneled through overlay
    EncapsulatedIn,             // overlay encapsulates underlay
    MirroredBy,                 // traffic mirrored to a tap/monitor
    BlockedBy,                  // connection blocked by firewall
    NAT_ted_To,                 // address translated to another

    // ── CROSS-MODAL ──
    /// Host placed in 3D building layout (109)
    PlacedIn3D,
    /// Network node geo-referenced (117)
    GeoReferenced,
    /// RF physical layer (118)
    CarriedByEM,
    /// Service implemented by code (101)
    ImplementedByCode,
    /// Links to control system (122)
    ControlPlaneOf,

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom, SimilarTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NetworkGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: NetworkEdgeType,
    pub weight: f32,
    pub provenance: EdgeProvenance,
    pub created_by_step: Option<u32>,
    pub version: u32,
    pub version_notes: Vec<VersionNote>,
    pub properties: HashMap<String, serde_json::Value>,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH STRUCTURE
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NetworkGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<NetworkGraphNode>,
    pub edges: Vec<NetworkGraphEdge>,
    pub root_node_id: u64,
    pub state: GraphStateType,
    pub state_history: Vec<GraphStateTransition>,
    pub created_at: String, pub updated_at: String,
    pub version: u32, pub version_notes: Vec<VersionNote>,
    #[serde(default)]
    pub zero_shot_relations: Vec<semantic_relations::AcceptedRelation>,
    #[serde(default)]
    pub zero_shot_rejected: Vec<semantic_relations::RejectedRelation>,
}

// ─────────────────────────────────────────────────────────────────────────────
// QUERY / HOOKS / DISPLAY
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NetworkGraphQuery {
    NodeDetail { node_id: u64 },
    HostsByType { host_type: String },
    ServicesByProtocol { protocol: String },
    HostsInSubnet { cidr: String },
    HostsInSecurityZone { zone_id: u64 },
    FlowsBetween { src_ip: String, dst_ip: String },
    AnomaliesBySeverity { min_severity: String },
    BGPPeers,
    CriticalHosts,
    ServiceDependencies { service_id: u64 },
    CrossModalLinks { node_id: u64 },
    AGIActivity, AllNodes, AllEdges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NetworkSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NetworkExportFormat {
    GraphML,            // standard graph format
    Cytoscape_JSON,     // Cytoscape network visualization
    D3_JSON,            // D3.js force graph
    GEXF,               // Gephi format
    GeoJSON,            // geo-referenced nodes
    CSV_Edgelist,       // simple edge list
    DOT,                // Graphviz
    Nmap_XML,           // nmap-compatible host list
    NetFlow_CSV,        // flow export
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NetworkDisplayMode {
    TopologyMap,            // force-directed or hierarchical topology
    SubnetHeatmap,          // subnet traffic heat map
    FlowSankey,             // flow volumes as Sankey
    ServiceDependencyGraph, // service dependency map
    GeoMap,                 // hosts on geographic map
    SecurityZoneView,       // zone-based segmentation
    TimelineView,           // temporal flow/anomaly timeline
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NetworkOperation {
    RefreshHostInventory,
    RecomputePaths,
    CrossLinkToGeo { geo_graph_id: u64 },
    CrossLinkToEM { em_graph_id: u64 },
    CrossLinkTo3D { three_d_graph_id: u64 },
    DetectSegmentation,
    ComputeResilienceMetrics,
    ExportTopologyFile,
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NetworkModalityOutput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    pub success: bool,
    pub graph_id: Option<u64>,
    pub graph: Option<NetworkGraph>,
    pub analysis: Option<NetworkAnalysisResult>,
    pub discovered_hosts: Option<Vec<NetworkHost>>,
    pub flow_paths: Option<Vec<FlowPath>>,
    pub resilience_metrics: Option<ResilienceMetrics>,
    pub path_analysis: Option<Vec<Vec<u64>>>,   // list of node-id paths
    pub anomalies: Option<Vec<NetworkAnomaly>>,
    pub segments: Option<Vec<NetworkSegment>>,
    pub query_result: Option<serde_json::Value>,
    pub export_path: Option<String>,
    /// Set by the LinkToModality action (shared/link_handler.rs); None for every other action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_result: Option<serde_json::Value>,
    pub error: Option<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// SHARED TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ProvisionalStatus { #[default] Planned, Generating, Generated, Validated, Finalized, Failed, RolledBack }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VersionNote { pub version: u32, pub note: String, pub step_index: Option<u32>, pub timestamp: String, pub change_type: ChangeType }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum ChangeType { #[default] Created, Updated, CrossLinked, EnrichedBySemantic, EnrichedByHook, RolledBack, Finalized }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum EdgeProvenance {
    #[default] Unknown, DerivedFromPrompt, DerivedFromChunk(u32), DerivedFromChunkGraph(u64),
    DerivedFromModalityGraph(u64), DerivedFromFile(String),
    DerivedFromAMT, DerivedFromBlueprint(u32), DerivedFromMethodology(u64),
    DerivedFromCrossModal, DerivedFromHook, VersionOf(u32), ForkedFrom(u64),
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GraphStateType { #[default] Created, SemanticEnriched, CrossLinked, Stable, Updated, ReValidating, Archived }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphStateTransition { pub from: GraphStateType, pub to: GraphStateType, pub timestamp: String, pub triggered_by_step: Option<u32> }

// ─────────────────────────────────────────────────────────────────────────────
// PIPELINE EXECUTOR
// ─────────────────────────────────────────────────────────────────────────────

struct PipelineExecutor { zsei_path: String, prompt_pipeline_path: String }

impl PipelineExecutor {
    fn new() -> Self {
        Self {
            zsei_path: env::var("OZONE_ZSEI_PATH").unwrap_or_else(|_| "./zsei_data".into()),
            prompt_pipeline_path: env::var("OZONE_PROMPT_PIPELINE_PATH").or_else(|_| env::var("OZONE_PROMPT_PIPELINE")).unwrap_or_else(|_| "./pipeline_9".into()),
        }
    }

    async fn llm_zero_shot(&self, prompt: &str, max_tokens: usize) -> Result<String, String> {
        let input = serde_json::json!({"action":"Prompt","call_site":"network:llm_zero_shot","prompt":prompt,"max_tokens":max_tokens,"temperature":0.05,"system_prompt":"Network topology analysis. Return only valid JSON."});
        let result: Result<serde_json::Value, String> = std::process::Command::new(&self.prompt_pipeline_path)
            .arg("--input").arg(input.to_string()).output()
            .map_err(|e| e.to_string())
            .and_then(|out| serde_json::from_slice(&out.stdout).map_err(|e| e.to_string()));
        capture::capture_zero_shot_call("network", "llm_zero_shot", prompt, &result);
        result.and_then(|r| r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string()))
    }

    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/network_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, g: &NetworkGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/network_{}.json", g.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/net_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(g).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/network_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, id: u64) -> Result<NetworkGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/network_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/net_graph_{}.json", self.zsei_path, id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", id, registered.display()))?).map_err(|e| e.to_string())
    }

    fn generate_id(&self) -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 }
    fn now_iso8601(&self) -> String { format!("{}", self.generate_id()) }
    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

impl PipelineExecutor {
    async fn classify_hosts_llm(&self, hosts: &[NetworkHost]) -> Vec<(u64, HostType, HostCriticality)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.classify_hosts_llm_proposed(hosts).await;
        crate::judge::vote_labels("network:host_class", proposed, |x| crate::judge::evidence_for(hosts, "host_id", x.0).map(|e| (e, format!("host type {:?}, criticality {:?}", x.1, x.2))), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn classify_hosts_llm_proposed(&self, hosts: &[NetworkHost]) -> Vec<(u64, HostType, HostCriticality)> {
        if hosts.is_empty() { return vec![]; }
        let host_list: Vec<serde_json::Value> = hosts.iter().map(|h| serde_json::json!({
            "host_id": h.host_id,
            "ips": h.ip_addresses,
            "hostname": h.hostname,
            "os": h.os_guess.as_ref().map(|o| &o.os_family),
            "open_ports": h.open_ports.iter().map(|p| serde_json::json!({"port": p.port, "svc": p.service_name})).collect::<Vec<_>>(),
            "is_internal": h.is_internal,
        })).collect();
        // E9 (2026-12-01): was `.take(N)` — items past N were never sent (a silent cut). Each item here is judged on its own (independent
        // classification), so batches are safe: sized to the READING window (shared/window_batch.rs), split and recursed in order; every item is sent.
        // one answer of the shape the prompt requests (18 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 32;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Classify each network host based on its characteristics.

Hosts:
{list_json}

Host type options: Server, Workstation, Router, Switch, Firewall, Printer, IoT, Phone, LoadBalancer, Hypervisor, Container
Criticality options: Low, Medium, High, Critical

Consider: servers with many open ports are High/Critical; IoT devices are typically Low;
infrastructure devices (routers/switches/firewalls) are Critical.

Return ONLY valid JSON array:
[{{"host_id": N, "host_type": "TypeName", "criticality": "Level"}}]"#);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&host_list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < hosts.len() {
            let mut out = Box::pin(self.classify_hosts_llm_proposed(&hosts[..fit])).await;
            out.extend(Box::pin(self.classify_hosts_llm_proposed(&hosts[fit..])).await);
            return out;
        }

        let prompt = render(&serde_json::to_string_pretty(&host_list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(host_list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || hosts.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if hosts.len() > 1 => {
                            let mid = hosts.len() / 2;
                            let mut both = Box::pin(self.classify_hosts_llm_proposed(&hosts[..mid])).await;
                            both.extend(Box::pin(self.classify_hosts_llm_proposed(&hosts[mid..])).await);
                            return both;
                        }
                        _ => Vec::new(),
                }).into_iter()
                    .filter_map(|v| {
                        let id = v["host_id"].as_u64()?;
                        let ht = match v["host_type"].as_str().unwrap_or("Unknown") {
                            "Server" => HostType::Server, "Workstation" => HostType::Workstation,
                            "Router" => HostType::Router, "Switch" => HostType::Switch,
                            "Firewall" => HostType::Firewall, "Printer" => HostType::Printer,
                            "IoT" => HostType::IoT, "Phone" => HostType::Phone,
                            "LoadBalancer" => HostType::LoadBalancer,
                            "Hypervisor" => HostType::Hypervisor,
                            _ => HostType::Unknown,
                        };
                        let crit = match v["criticality"].as_str().unwrap_or("Unknown") {
                            "Low" => HostCriticality::Low, "Medium" => HostCriticality::Medium,
                            "High" => HostCriticality::High, "Critical" => HostCriticality::Critical,
                            _ => HostCriticality::Unknown,
                        };
                        Some((id, ht, crit))
                    }).collect()
            }
            Err(_) => vec![],
        }
    }

    async fn identify_security_zones_llm(&self, subnets: &[Subnet], hosts: &[NetworkHost]) -> Vec<(u64, String, TrustLevel)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.identify_security_zones_llm_proposed(subnets, hosts).await;
        crate::judge::vote_labels("network:security_zone", proposed, |x| crate::judge::evidence_for(subnets, "subnet_id", x.0).map(|e| (e, format!("security zone {} at trust level {:?}", x.1, x.2))), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn identify_security_zones_llm_proposed(&self, subnets: &[Subnet], hosts: &[NetworkHost]) -> Vec<(u64, String, TrustLevel)> {
        if subnets.is_empty() { return vec![]; }
        let sn_list: Vec<serde_json::Value> = subnets.iter().map(|s| serde_json::json!({
            "subnet_id": s.subnet_id, "cidr": s.cidr, "name": s.name,
            "is_dmz": s.is_dmz, "vlan_id": s.vlan_id, "host_count": s.host_count,
        })).collect();

        let prompt = format!(r#"
Classify each network subnet into a security zone based on its characteristics.

Subnets:
{}

Trust levels: Untrusted (internet/external), Restricted (DMZ/guest), Internal (corporate), Trusted (datacenter/server), Management (admin)

Return ONLY valid JSON array:
[{{"subnet_id": N, "zone_name": "ZoneName", "trust_level": "Level"}}]"#,
            serde_json::to_string_pretty(&sn_list).unwrap_or_default());

        match self.llm_zero_shot(&prompt, 400).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                serde_json::from_str::<Vec<serde_json::Value>>(&json_str).unwrap_or_default().into_iter()
                    .filter_map(|v| {
                        let id = v["subnet_id"].as_u64()?;
                        let name = v["zone_name"].as_str().unwrap_or("Unknown").to_string();
                        let trust = match v["trust_level"].as_str().unwrap_or("Unknown") {
                            "Untrusted" => TrustLevel::Untrusted, "Restricted" => TrustLevel::Restricted,
                            "Internal" => TrustLevel::Internal, "Trusted" => TrustLevel::Trusted,
                            "Management" => TrustLevel::Management, _ => TrustLevel::Unknown,
                        };
                        Some((id, name, trust))
                    }).collect()
            }
            Err(_) => vec![],
        }
    }

    async fn infer_semantic_relationships(&self, nodes: &[NetworkGraphNode]) -> Vec<(u64, u64, NetworkEdgeType, String)> {
        self.infer_semantic_relationships_validated(nodes).await.0
    }

    async fn infer_semantic_relationships_validated(&self, nodes: &[NetworkGraphNode]) -> (Vec<(u64, u64, NetworkEdgeType, String)>, semantic_relations::Validated) {
        // EVERY node is covered (doctrine audit #10, 2026-11-04): overlapping windows of 30 instead of "the first 30 nodes at 80 chars each";
        // accepted/rejected sets are merged, duplicate (from,to) legacy pairs removed.
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let mut legacy_all = Vec::new();
        let mut validated_all = semantic_relations::Validated::default();
        for (a, b) in semantic_relations::windows_for(&nodes.iter().map(|n| n.content.len()).collect::<Vec<usize>>()) {
            let (legacy, validated) = self.infer_semantic_relationships_window(&nodes[a..b]).await;
            for e in legacy {
                if !legacy_all.iter().any(|x: &_| { let x: &(u64, u64, _, String) = x; x.0 == e.0 && x.1 == e.1 }) { legacy_all.push(e); }
            }
            validated_all.accepted.extend(validated.accepted);
            validated_all.rejected.extend(validated.rejected);
        }
        // NOMINATION -> JUDGE (2026-12-16): these were written as edges after a structural check only. Each is voted on; a NO is no edge, and its accepted record goes with it (the update path persists `accepted`).
        let describe = |id: &u64| nodes.iter().find(|n| n.node_id == *id).map(|n| format!("{:?}: {}", n.node_type, n.content));
        let (legacy_all, refused) = crate::judge::vote_relations("network:proposed_relation", legacy_all, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated_all.accepted.retain(|a| legacy_all.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated_all.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (legacy_all, validated_all)
    }

    async fn infer_semantic_relationships_window(&self, nodes: &[NetworkGraphNode]) -> (Vec<(u64, u64, NetworkEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        let node_list: Vec<serde_json::Value> = nodes.iter().map(|n| serde_json::json!({
            "node_id": n.node_id, "type": format!("{:?}", n.node_type),
            "content": n.content.to_string(),
            "ip": n.ip_address, "port": n.port, "protocol": n.protocol,
        })).collect();

        let prompt = format!(r#"
Identify semantic network relationships between these nodes not already captured structurally.

Nodes: {}

Types: TopologicallyConnected, TransmitsTo, RoutedThrough, FirewalledBy, DependsOnService,
ResolvedBy, AuthenticatedBy, BGPPeersWith, InSubnet, ForwardedBy, TunneledThrough,
Affects, CausedBy, Enables, DerivedFrom, SimilarTo

Also give each item "relation" (one of the Types above, exactly as written) and "evidence" (a short reason naming what the two nodes share).

Return ONLY valid JSON array:
[{{"from_node_id": N, "to_node_id": M, "edge_type": "TypeName", "reason": "brief", "relation": "TypeName", "evidence": "brief"}}]"#,
            serde_json::to_string_pretty(&node_list).unwrap_or_default());

        match self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                let items: Vec<serde_json::Value> = serde_json::from_str(&json_str).unwrap_or_default();
                let proposal = serde_json::json!({"relations": items.iter().map(|v| serde_json::json!({
                    "from": v["from_node_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
                    "to": v["to_node_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
                    "relation": v["relation"].as_str().unwrap_or(""),
                    "evidence": v["evidence"].as_str().unwrap_or(""),
                })).collect::<Vec<_>>()});
                let ids: Vec<String> = nodes.iter().map(|n| n.node_id.to_string()).collect();
                let validated = semantic_relations::validate_structural(&proposal, &ids);
                // Edges come only from the validated accepted set. A raw proposal
                // the validator rejected stays in zero_shot_rejected, not an edge.
                let accepted: std::collections::HashSet<(String, String, String)> = validated.accepted.iter()
                    .map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone())))
                    .collect();
                let legacy: Vec<(u64, u64, NetworkEdgeType, String)> = items.iter().filter_map(|v| {
                    let from = v["from_node_id"].as_u64()?;
                    let to = v["to_node_id"].as_u64()?;
                    let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                    if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                    let etype = map_net_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                    let reason = v["reason"].as_str().unwrap_or("").to_string();
                    Some((from, to, etype, reason))
                }).collect();
                (legacy, validated)
            }
            Err(_) => (vec![], semantic_relations::Validated::default()),
        }
    }

    // 2026-12-11: superseded (kept, not removed) by `dijkstra_shortest_path` below — this BFS counted hops
    // only, read no edge weight, and was the reason `PathAnalysis` returned one path for every `path_type`.
    #[allow(dead_code)]
    // Breadth-first shortest path between two node IDs in the graph
    fn find_shortest_path(nodes: &[NetworkGraphNode], edges: &[NetworkGraphEdge], src: u64, dst: u64) -> Option<Vec<u64>> {
        use std::collections::VecDeque;
        let valid: std::collections::HashSet<u64> = nodes.iter().map(|n| n.node_id).collect();
        if !valid.contains(&src) || !valid.contains(&dst) { return None; }

        // Build adjacency list
        let mut adj: HashMap<u64, Vec<u64>> = HashMap::new();
        for e in edges {
            adj.entry(e.from_node).or_default().push(e.to_node);
            adj.entry(e.to_node).or_default().push(e.from_node);
        }

        let mut visited: std::collections::HashSet<u64> = std::collections::HashSet::new();
        let mut queue: VecDeque<Vec<u64>> = VecDeque::new();
        queue.push_back(vec![src]);
        visited.insert(src);

        while let Some(path) = queue.pop_front() {
            let last = *path.last().unwrap();
            if last == dst { return Some(path); }
            if let Some(neighbors) = adj.get(&last) {
                for &nbr in neighbors {
                    if !visited.contains(&nbr) {
                        visited.insert(nbr);
                        let mut new_path = path.clone();
                        new_path.push(nbr);
                        queue.push_back(new_path);
                    }
                }
            }
        }
        None
    }

    // 2026-12-12: superseded (kept, not removed) by `yen_k_shortest_loopless` below — this was the old answer to
    // `PathType::AllPaths`: every simple path of at most `max_depth` nodes by depth-first search, with the depth
    // fixed at 8 and no cost read. The enumeration is now exact, cost-ordered and not bounded by depth.
    #[allow(dead_code)]
    fn all_simple_paths_within(nodes: &[NetworkGraphNode], edges: &[NetworkGraphEdge], src: u64, dst: u64, max_depth: usize) -> Vec<Vec<u64>> {
        let valid: std::collections::HashSet<u64> = nodes.iter().map(|n| n.node_id).collect();
        if !valid.contains(&src) || !valid.contains(&dst) { return Vec::new(); }
        let mut adj: HashMap<u64, Vec<u64>> = HashMap::new();
        for e in edges {
            adj.entry(e.from_node).or_default().push(e.to_node);
            adj.entry(e.to_node).or_default().push(e.from_node);
        }
        let mut found: Vec<Vec<u64>> = Vec::new();
        let mut stack: Vec<(Vec<u64>, std::collections::HashSet<u64>)> = Vec::new();
        let mut init_visited = std::collections::HashSet::new();
        init_visited.insert(src);
        stack.push((vec![src], init_visited));
        while let Some((path, visited)) = stack.pop() {
            if path.len() > max_depth { continue; }
            let last = *path.last().unwrap();
            if last == dst { found.push(path); continue; }
            if let Some(nbrs) = adj.get(&last) {
                for &nbr in nbrs {
                    if !visited.contains(&nbr) {
                        let mut np = path.clone();
                        np.push(nbr);
                        let mut nv = visited.clone();
                        nv.insert(nbr);
                        stack.push((np, nv));
                    }
                }
            }
        }
        found
    }

    /// RESILIENCE METRICS — MEASURED on the undirected graph (2026-12-01). WAS heuristic labels: diameter = √n, average path length = log_d(n),
    /// "clustering coefficient" = edges / possible edges (that is DENSITY), connectivity = minimum degree, "single points of failure" = degree-1
    /// leaves (not cut vertices), "betweenness" = degree / n and only the top 5. NOW:
    ///   - distances: BFS from every node; `diameter` = longest finite shortest path, `avg_path_length` = mean over connected ordered pairs
    ///     (a disconnected graph is measured over its connected pairs, never padded);
    ///   - `betweenness_centrality_top` = Brandes betweenness for EVERY node (unnormalised pair counts), sorted descending — no top-5 cut;
    ///   - `clustering_coefficient` = mean local clustering coefficient (triangles / possible neighbour pairs, nodes of degree < 2 count 0);
    ///   - `single_points_of_failure` = articulation points (Tarjan low-link);
    ///   - connectivity: 0 when disconnected; 1 when a cut vertex / bridge exists; otherwise the LOWER BOUND 2 (biconnected / 2-edge-connected;
    ///     the exact k needs max-flow and is not computed — stated here, never the minimum degree).
    /// Parallel edges and self-loops are ignored for these structural measures.
    fn compute_resilience_metrics(nodes: &[NetworkGraphNode], edges: &[NetworkGraphEdge]) -> ResilienceMetrics {
        let n = nodes.len();
        if n == 0 { return ResilienceMetrics::default(); }
        let idx: HashMap<u64, usize> = nodes.iter().enumerate().map(|(i, nd)| (nd.node_id, i)).collect();
        let mut nbr: Vec<std::collections::BTreeSet<usize>> = vec![Default::default(); n];
        for e in edges {
            if let (Some(&a), Some(&b)) = (idx.get(&e.from_node), idx.get(&e.to_node)) {
                if a != b { nbr[a].insert(b); nbr[b].insert(a); }
            }
        }
        let adj: Vec<Vec<usize>> = nbr.iter().map(|s| s.iter().copied().collect()).collect();

        // distances (BFS from every node) + Brandes betweenness in the same sweep
        let mut diameter = 0u32;
        let (mut path_sum, mut path_cnt) = (0f64, 0u64);
        let mut between = vec![0f64; n];
        let mut components = 0usize;
        let mut seen_comp = vec![false; n];
        for s0 in 0..n {
            let mut dist = vec![-1i64; n];
            let mut sigma = vec![0f64; n];
            let mut preds: Vec<Vec<usize>> = vec![Vec::new(); n];
            let mut order: Vec<usize> = Vec::new();
            let mut q = std::collections::VecDeque::new();
            dist[s0] = 0; sigma[s0] = 1.0; q.push_back(s0);
            while let Some(v) = q.pop_front() {
                order.push(v);
                for &w in &adj[v] {
                    if dist[w] < 0 { dist[w] = dist[v] + 1; q.push_back(w); }
                    if dist[w] == dist[v] + 1 { sigma[w] += sigma[v]; preds[w].push(v); }
                }
            }
            if !seen_comp[s0] { components += 1; for &v in &order { seen_comp[v] = true; } }
            for &v in &order { if v != s0 { diameter = diameter.max(dist[v] as u32); path_sum += dist[v] as f64; path_cnt += 1; } }
            let mut delta = vec![0f64; n];
            for &w in order.iter().rev() {
                for &v in &preds[w] { delta[v] += sigma[v] / sigma[w] * (1.0 + delta[w]); }
                if w != s0 { between[w] += delta[w]; }
            }
        }
        // undirected graph: every pair was counted from both ends
        let mut betweenness: Vec<(u64, f64)> = (0..n).map(|i| (nodes[i].node_id, between[i] / 2.0)).collect();
        betweenness.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let avg_path_length = if path_cnt > 0 { path_sum / path_cnt as f64 } else { 0.0 };

        // mean local clustering coefficient
        let mut cc_sum = 0f64;
        for v in 0..n {
            let d = adj[v].len();
            if d < 2 { continue; }
            let mut links = 0usize;
            for (a, &x) in adj[v].iter().enumerate() { for &y in &adj[v][a + 1..] { if nbr[x].contains(&y) { links += 1; } } }
            cc_sum += links as f64 / (d * (d - 1) / 2) as f64;
        }
        let clustering = cc_sum / n as f64;

        // articulation points + bridges (iterative Tarjan low-link)
        let mut disc = vec![0usize; n];
        let mut low = vec![0usize; n];
        let mut visited = vec![false; n];
        let mut is_art = vec![false; n];
        let mut bridges = 0usize;
        let mut timer = 0usize;
        for r in 0..n {
            if visited[r] { continue; }
            let mut stack: Vec<(usize, usize, usize)> = vec![(r, usize::MAX, 0)]; // (node, parent, next neighbour index)
            visited[r] = true; timer += 1; disc[r] = timer; low[r] = timer;
            let mut root_children = 0usize;
            while let Some(&mut (v, parent, ref mut ni)) = stack.last_mut() {
                if *ni < adj[v].len() {
                    let w = adj[v][*ni];
                    *ni += 1;
                    if w == parent { continue; }
                    if visited[w] { low[v] = low[v].min(disc[w]); }
                    else {
                        visited[w] = true; timer += 1; disc[w] = timer; low[w] = timer;
                        if v == r { root_children += 1; }
                        stack.push((w, v, 0));
                    }
                } else {
                    stack.pop();
                    if let Some(&(p, _, _)) = stack.last() {
                        low[p] = low[p].min(low[v]);
                        if low[v] > disc[p] { bridges += 1; }
                        if p != r && low[v] >= disc[p] { is_art[p] = true; }
                    }
                }
            }
            if root_children > 1 { is_art[r] = true; }
        }
        let single_points: Vec<u64> = (0..n).filter(|&i| is_art[i]).map(|i| nodes[i].node_id).collect();
        let any_art = !single_points.is_empty();
        let node_conn: u32 = if components > 1 { 0 } else if any_art || n < 3 { 1 } else { 2 };
        let edge_conn: u32 = if components > 1 { 0 } else if bridges > 0 || n < 2 { 1 } else { 2 };

        ResilienceMetrics {
            node_connectivity: node_conn,
            edge_connectivity: edge_conn,
            diameter,
            avg_path_length,
            clustering_coefficient: clustering,
            betweenness_centrality_top: betweenness,
            single_points_of_failure: single_points,
            redundant_path_count: HashMap::new(),
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // PATH ANALYSIS — 2026-12-11 (register: network `PathAnalysis`, an echo: one shortest path was
    // returned as both redundant and critical). The pieces below compute, on the stored graph:
    // the shortest path by Dijkstra on a binary heap, the k shortest loopless paths by Yen's
    // algorithm, the redundancy of the best path against every alternative (link-disjoint and
    // node-disjoint within a stretch factor), and the criticality of every link of the best path
    // (exact Dijkstra recompute on the graph without that link). No cap besides the k the input
    // requests: every best-path link is tested, every path found is returned.
    // ─────────────────────────────────────────────────────────────────────────

    /// The cost of one stored link under a metric. The input names the metric when it states one,
    /// else the method default "hops" (both named in the output):
    ///   - "hops": 1 per link. Every link has it; nothing can be missing.
    ///   - "weight": the stored edge `weight` (f32, widened to f64). `create_graph` writes 1.0
    ///     ("present") on every edge it builds, so on a stored graph this is usually hop count again.
    ///   - "avg_latency_ms": the measured latency an edge's `properties` map states (written for
    ///     service-dependency edges). A link that states no value, a non-number, a negative or a
    ///     non-finite one is NOT silently defaulted: it is reported (the reason is collected in
    ///     `unusable`) and left out of this run — a missing measurement never pretends to be one.
    fn link_cost(edge: &NetworkGraphEdge, metric: &str) -> Result<f64, String> {
        match metric {
            "hops" => Ok(1.0),
            "weight" => {
                if edge.weight.is_finite() && edge.weight >= 0.0 {
                    Ok(edge.weight as f64)
                } else {
                    Err(format!("link {} states weight {}, which is not a usable cost (a finite number of at least zero is required)", edge.edge_id, edge.weight))
                }
            }
            "avg_latency_ms" => match edge.properties.get("avg_latency_ms") {
                None => Err(format!("link {} states no avg_latency_ms in its properties", edge.edge_id)),
                Some(v) => match v.as_f64() {
                    None => Err(format!("link {} states avg_latency_ms that is not a JSON number", edge.edge_id)),
                    Some(c) if !c.is_finite() => Err(format!("link {} states a non-finite avg_latency_ms", edge.edge_id)),
                    Some(c) if c < 0.0 => Err(format!("link {} states a negative avg_latency_ms ({c})", edge.edge_id)),
                    Some(c) => Ok(c),
                },
            },
            other => Err(format!("unknown metric \"{other}\"; this method reads \"hops\", \"weight\" or \"avg_latency_ms\"")),
        }
    }

    /// The sum of a list of link costs; None when any link's cost cannot be read (the reason goes
    /// into `unusable`). Reads the stored edges — a banned link still has its stated cost.
    fn sum_link_cost(links: &[u64], edges: &[NetworkGraphEdge], metric: &str, unusable: &mut Vec<String>) -> Option<f64> {
        let mut total = 0.0f64;
        for link in links {
            let e = edges.iter().find(|e| e.edge_id == *link)?;
            match Self::link_cost(e, metric) {
                Ok(c) => total += c,
                Err(reason) => { unusable.push(reason); return None; }
            }
        }
        if total.is_finite() { Some(total) } else { None }
    }

    /// Weighted Dijkstra over the stored graph — undirected unless `directed` — on a
    /// `BinaryHeap<Reverse<..>>` (no new dependency; the cost is wrapped in `OrderedCost`, which is
    /// total because every cost is validated finite before it enters). `banned_links` / `banned_nodes`
    /// are the removals Yen's algorithm and the criticality test apply; the stored graph itself is
    /// never mutated. Self-loops are skipped (they never shorten a path). Returns None when the
    /// target is unreachable — which includes a banned source or target.
    fn dijkstra_shortest_path(
        nodes: &[NetworkGraphNode], edges: &[NetworkGraphEdge],
        source: u64, target: u64, metric: &str, directed: bool,
        banned_links: &std::collections::HashSet<u64>, banned_nodes: &std::collections::HashSet<u64>,
        unusable: &mut Vec<String>,
    ) -> Option<FoundPath> {
        let idx: HashMap<u64, usize> = nodes.iter().enumerate().map(|(i, n)| (n.node_id, i)).collect();
        let (s, t) = match (idx.get(&source), idx.get(&target)) {
            (Some(&s), Some(&t)) => (s, t),
            _ => return None, // the caller validates ids first; a banned endpoint falls out here too
        };
        // adjacency: (neighbour node index, link id, cost per link)
        let mut adj: Vec<Vec<(usize, u64, f64)>> = vec![Vec::new(); nodes.len()];
        for e in edges {
            if e.from_node == e.to_node || banned_links.contains(&e.edge_id) { continue; }
            if banned_nodes.contains(&e.from_node) || banned_nodes.contains(&e.to_node) { continue; }
            if let (Some(&a), Some(&b)) = (idx.get(&e.from_node), idx.get(&e.to_node)) {
                match Self::link_cost(e, metric) {
                    Ok(cost) => {
                        adj[a].push((b, e.edge_id, cost));
                        if !directed { adj[b].push((a, e.edge_id, cost)); }
                    }
                    Err(reason) => unusable.push(reason),
                }
            }
        }
        let mut dist = vec![f64::INFINITY; nodes.len()];
        let mut parent = vec![None::<usize>; nodes.len()];
        let mut parent_link = vec![None::<u64>; nodes.len()];
        let mut done = vec![false; nodes.len()];
        let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<(OrderedCost, usize)>> = std::collections::BinaryHeap::new();
        dist[s] = 0.0;
        heap.push(std::cmp::Reverse((OrderedCost(0.0), s)));
        while let Some(std::cmp::Reverse((OrderedCost(d), u))) = heap.pop() {
            if done[u] { continue; }
            done[u] = true;
            if u == t { break; }
            for &(v, link, cost) in &adj[u] {
                if done[v] { continue; }
                let nd = d + cost;
                if !nd.is_finite() {
                    // a finite cost plus a finite cost can only overflow on absurd magnitudes; that
                    // step is reported and not taken rather than a non-finite total reported
                    unusable.push(format!("a path cost through link {link} overflowed to a non-finite value; that step was not taken"));
                    continue;
                }
                if nd < dist[v] {
                    dist[v] = nd;
                    parent[v] = Some(u);
                    parent_link[v] = Some(link);
                    heap.push(std::cmp::Reverse((OrderedCost(nd), v)));
                }
            }
        }
        if !dist[t].is_finite() { return None; }
        // walk the parent chain back to the source (node, the link used to reach it), target → source
        let mut chain: Vec<(usize, u64)> = Vec::new();
        let mut cur = t;
        while cur != s {
            match (parent[cur], parent_link[cur]) {
                (Some(p), Some(l)) => { chain.push((cur, l)); cur = p; }
                _ => return None, // disconnected mid-chain: defensive, dist above already said unreachable
            }
        }
        let mut path_nodes: Vec<u64> = vec![nodes[s].node_id];
        let mut path_links: Vec<u64> = Vec::new();
        for (node_i, link) in chain.iter().rev() {
            path_nodes.push(nodes[*node_i].node_id);
            path_links.push(*link);
        }
        Some(FoundPath { nodes: path_nodes, links: path_links, cost: dist[t] })
    }

    /// The most loopless paths one run enumerates when the request names every path and no count.
    /// A graph that holds more than this between the two nodes is refused with the count reached —
    /// a failure that says so, never a shorter list reported as every path.
    const EVERY_PATH_ENUMERATION_LIMIT: usize = 10_000;

    /// Yen's k shortest loopless paths. The first path is the plain Dijkstra one; each next path is
    /// grown from a spur: for every prefix of the newest found path, the link each already-found
    /// path takes out of the spur node is banned and the prefix's inner nodes are removed, and a
    /// spur path is computed exactly on that reduced graph. Every candidate so made stays in the
    /// candidate set until it is chosen, and each round chooses the one with the lowest cost (ties
    /// broken by the node list, so the result is deterministic) — that is Yen's algorithm, and it
    /// is what makes the paths the k SHORTEST in cost order, not merely k loopless paths
    /// (2026-12-12: the first version rebuilt the set from the newest path alone each round, which
    /// can skip a shorter path that deviates from an older one). The set ends when k paths are
    /// found or no loopless candidate is left: no cap besides the k asked for. Err only when
    /// `every_path` is set and candidates remain at `EVERY_PATH_ENUMERATION_LIMIT`.
    fn yen_k_shortest_loopless(
        nodes: &[NetworkGraphNode], edges: &[NetworkGraphEdge],
        source: u64, target: u64, k: usize, metric: &str, directed: bool,
        every_path: bool,
        unusable: &mut Vec<String>,
    ) -> Result<Vec<FoundPath>, String> {
        let empty: std::collections::HashSet<u64> = std::collections::HashSet::new();
        let mut found: Vec<FoundPath> = Vec::new();
        match Self::dijkstra_shortest_path(nodes, edges, source, target, metric, directed, &empty, &empty, unusable) {
            Some(first) => found.push(first),
            None => return Ok(found),
        }
        // the node lists of the paths found and of the candidates waiting, for a membership test that
        // does not grow with the number of candidates (an every-path enumeration can hold many)
        let mut seen: std::collections::HashSet<Vec<u64>> = found.iter().map(|p| p.nodes.clone()).collect();
        let mut pending: std::collections::HashSet<Vec<u64>> = std::collections::HashSet::new();
        // the waiting candidates, least cost first (ties: the smaller node list), in a binary heap so
        // that choosing one does not walk the whole set
        let mut candidates: std::collections::BinaryHeap<std::cmp::Reverse<(OrderedCost, Vec<u64>, Vec<u64>)>> = std::collections::BinaryHeap::new();
        while found.len() < k {
            let last = match found.last() { Some(p) => p.clone(), None => break };
            if last.nodes.len() < 2 { break; }
            for spur_i in 0..last.nodes.len() - 1 {
                let spur = last.nodes[spur_i];
                let root: Vec<u64> = last.nodes[..=spur_i].to_vec();
                let root_links: Vec<u64> = last.links[..spur_i].to_vec();
                // ban the link every already-found path takes out of the spur node, and the root's inner nodes
                let mut banned_links: std::collections::HashSet<u64> = std::collections::HashSet::new();
                for p in &found {
                    if p.nodes.len() > spur_i && p.nodes[..=spur_i] == root[..] {
                        if let Some(&l) = p.links.get(spur_i) { banned_links.insert(l); }
                    }
                }
                let banned_nodes: std::collections::HashSet<u64> = last.nodes[..spur_i].iter().copied().collect();
                let spur_path = Self::dijkstra_shortest_path(nodes, edges, spur, target, metric, directed, &banned_links, &banned_nodes, unusable);
                let spur_path = match spur_path { Some(p) => p, None => continue };
                let root_cost = match Self::sum_link_cost(&root_links, edges, metric, unusable) { Some(c) => c, None => continue };
                // root without its spur node, then the spur path (the spur node enters exactly once)
                let candidate = FoundPath {
                    nodes: root[..root.len() - 1].iter().copied().chain(spur_path.nodes.iter().copied()).collect(),
                    links: root_links.iter().copied().chain(spur_path.links.iter().copied()).collect(),
                    cost: root_cost + spur_path.cost,
                };
                // a candidate the run already holds — as a found path or as a pending candidate — is not added twice
                if seen.contains(&candidate.nodes) || pending.contains(&candidate.nodes) { continue; }
                let FoundPath { cost, nodes: cand_nodes, links: cand_links } = candidate;
                pending.insert(cand_nodes.clone());
                candidates.push(std::cmp::Reverse((OrderedCost(cost), cand_nodes, cand_links)));
            }
            // the least candidate leaves the set (every entry is distinct and is popped once)
            match candidates.pop() {
                Some(std::cmp::Reverse((OrderedCost(cost), cand_nodes, cand_links))) => {
                    pending.remove(&cand_nodes);
                    seen.insert(cand_nodes.clone());
                    found.push(FoundPath { nodes: cand_nodes, links: cand_links, cost });
                }
                None => break,
            }
        }
        if every_path && !candidates.is_empty() {
            return Err(format!(
                "the graph holds more than {} loopless paths from {} to {} — that many were enumerated when this method stopped and more remain; a request that names every path is answered only when every one can be returned. Name requested_paths for that many of the shortest",
                found.len(), source, target,
            ));
        }
        Ok(found)
    }

    /// The whole PathAnalysis computation, independent of the executor so the tests call it directly.
    /// Every parameter the input may leave out is an Option here; whatever default is used is named
    /// in the output. Returns the result JSON (with a "basis") and the node lists of the paths for
    /// the legacy `path_analysis` output field — or Err(reason): an empty graph, an unknown id, an
    /// unreachable target, an unknown metric or a bad k / stretch factor is a failure, never an
    /// empty success.
    fn path_analysis_core(
        nodes: &[NetworkGraphNode], edges: &[NetworkGraphEdge],
        source_node_id: u64, target_node_id: u64,
        path_type_label: &str,
        metric: Option<&str>, requested_paths: Option<usize>, stretch_factor: Option<f64>, directed: Option<bool>,
    ) -> Result<(serde_json::Value, Vec<Vec<u64>>), String> {
        if nodes.is_empty() { return Err("the graph holds no node; nothing was computed".to_string()); }
        if source_node_id == target_node_id {
            return Err(format!("source and target are the same node ({source_node_id}); a path analysis needs two distinct nodes"));
        }
        let metric_name = metric.unwrap_or("hops");
        if !["hops", "weight", "avg_latency_ms"].iter().any(|m| *m == metric_name) {
            return Err(format!("unknown metric \"{metric_name}\"; this method reads \"hops\", \"weight\" or \"avg_latency_ms\""));
        }
        // a request that names every path and states no count enumerates until no loopless path is left
        let every_path = path_type_label == "AllPaths" && requested_paths.is_none();
        let k = match requested_paths {
            Some(k) if k < 1 => return Err("requested_paths must be at least 1".to_string()),
            Some(k) => k,
            None if every_path => Self::EVERY_PATH_ENUMERATION_LIMIT,
            None => 3, // the method's parameter, named in the output
        };
        let stretch = match stretch_factor {
            Some(s) if !s.is_finite() || s < 1.0 => return Err(format!("stretch_factor must be a finite number of at least 1.0, got {s}")),
            Some(s) => s,
            None => 1.5, // the method's parameter, named in the output
        };
        let directed_was_named = directed.is_some();
        let directed = directed.unwrap_or(false);
        let mut missing: Vec<String> = Vec::new();
        if !nodes.iter().any(|n| n.node_id == source_node_id) { missing.push(format!("source {source_node_id}")); }
        if !nodes.iter().any(|n| n.node_id == target_node_id) { missing.push(format!("target {target_node_id}")); }
        if !missing.is_empty() {
            return Err(format!(
                "{} not a node of the stored graph — what was found: {} node(s) and {} link(s); nothing was computed",
                missing.join(" and "), nodes.len(), edges.len(),
            ));
        }
        let mut unusable: Vec<String> = Vec::new();
        let found = Self::yen_k_shortest_loopless(nodes, edges, source_node_id, target_node_id, k, metric_name, directed, every_path, &mut unusable)?;
        let best = match found.first() {
            Some(p) => p,
            None => return Err(format!(
                "no path from {source_node_id} to {target_node_id} on the stored graph — what was found: {} node(s) and {} link(s) walked as {}; nothing was computed",
                nodes.len(), edges.len(), if directed { "directed" } else { "undirected" },
            )),
        };
        let cost_basis = match metric_name {
            "hops" => if metric.is_some() {
                "hop count: each stored link costs 1 (the metric the input named)".to_string()
            } else {
                "hop count: each stored link costs 1 (the input named no metric; the method default is hops)".to_string()
            },
            "weight" => "the stored edge weight per link, summed over the path (what create_graph writes: 1.0 = present, so on a stored graph this is usually hop count)".to_string(),
            _ => "the avg_latency_ms each link's properties state, summed over the path in milliseconds; a link stating no value (or a non-number, negative or non-finite one) is reported under unusable_links and left out of this run — no default is substituted".to_string(),
        };

        // ── the paths: every one Yen found, in cost order ──
        let paths_json: Vec<serde_json::Value> = found.iter().enumerate().map(|(i, p)| serde_json::json!({
            "rank": i + 1,
            "nodes": p.nodes,
            "links": p.links,
            "cost": p.cost,
            "cost_basis": cost_basis,
        })).collect();

        // ── redundancy: the best path against each alternative, computed per pair, not assumed ──
        let best_links: std::collections::HashSet<u64> = best.links.iter().copied().collect();
        let inner = |v: &Vec<u64>| -> Vec<u64> { if v.len() >= 2 { v[1..v.len() - 1].to_vec() } else { Vec::new() } };
        let best_inner: std::collections::HashSet<u64> = inner(&best.nodes).into_iter().collect();
        let mut alternatives: Vec<serde_json::Value> = Vec::new();
        let mut qualifying: Vec<usize> = Vec::new();
        let mut least_stretch: Option<(f64, usize)> = None;
        for (i, alt) in found.iter().enumerate().skip(1) {
            let alt_links: std::collections::HashSet<u64> = alt.links.iter().copied().collect();
            let alt_inner: std::collections::HashSet<u64> = inner(&alt.nodes).into_iter().collect();
            let mut shared_links: Vec<u64> = best_links.intersection(&alt_links).copied().collect();
            shared_links.sort();
            let mut shared_nodes: Vec<u64> = best_inner.intersection(&alt_inner).copied().collect();
            shared_nodes.sort();
            let link_disjoint = shared_links.is_empty();
            let node_disjoint = shared_nodes.is_empty();
            let (alt_stretch, stretch_note): (Option<f64>, Option<&str>) = if best.cost > 0.0 {
                (Some(alt.cost / best.cost), None)
            } else {
                (None, Some("the best path costs 0 (zero-cost links), so a stretch ratio is not defined"))
            };
            // an alternative qualifies when it shares no link or no inner node with the best path
            // AND its cost is at most best_cost × stretch_factor (the epsilon keeps a boundary
            // stretch like exactly 1.5 from failing on float representation)
            let within = match alt_stretch { Some(s) => s <= stretch + 1e-9, None => false };
            let qualifies = (link_disjoint || node_disjoint) && within;
            let rank = i + 1;
            if qualifies { qualifying.push(rank); }
            else {
                let key = alt_stretch.unwrap_or(f64::INFINITY);
                if least_stretch.map_or(true, |(s, _)| key < s) { least_stretch = Some((key, rank)); }
            }
            alternatives.push(serde_json::json!({
                "rank": rank,
                "nodes": alt.nodes,
                "links": alt.links,
                "cost": alt.cost,
                "stretch": alt_stretch,
                "stretch_note": stretch_note,
                "link_disjoint": link_disjoint,
                "shared_links": shared_links,
                "node_disjoint_excluding_endpoints": node_disjoint,
                "shared_inner_nodes": shared_nodes,
                "within_stretch_factor": within,
                "disjoint_alternative_within_stretch": qualifies,
            }));
        }
        let redundancy = serde_json::json!({
            "redundant": !qualifying.is_empty(),
            "verdict": if qualifying.is_empty() {
                "no disjoint alternative within the stretch factor"
            } else {
                "a link- or node-disjoint alternative exists within the stretch factor"
            },
            "decision_rule": "an alternative counts when it shares no link, or no inner node (endpoints excluded), with the best path AND costs at most best_cost × stretch_factor",
            "stretch_factor_used": stretch,
            "stretch_factor_named_by_input": stretch_factor.is_some(),
            "alternatives": alternatives,
            "qualifying_alternatives": qualifying,
            "least_stretch_alternative_rank": least_stretch.map(|(_, r)| r),
            "least_stretch_note": if least_stretch.is_some() {
                "the alternative above is the least-stretch one that does NOT qualify: it shares a link or an inner node with the best path, or it is beyond the stretch factor — reported as what it is"
            } else if qualifying.is_empty() {
                "no alternative exists to report (the best path is the only loopless path found)"
            } else {
                "every alternative qualified, so there is no near-miss to report"
            },
        });

        // ── criticality: every link of the best path is tested, no cap ──
        let link_ends: HashMap<u64, (u64, u64)> = edges.iter().map(|e| (e.edge_id, (e.from_node, e.to_node))).collect();
        let empty: std::collections::HashSet<u64> = std::collections::HashSet::new();
        let mut critical_links: Vec<serde_json::Value> = Vec::new();
        for link_id in &best.links {
            let mut banned: std::collections::HashSet<u64> = std::collections::HashSet::new();
            banned.insert(*link_id);
            let rerun = Self::dijkstra_shortest_path(nodes, edges, source_node_id, target_node_id, metric_name, directed, &banned, &empty, &mut unusable);
            let ends = match link_ends.get(link_id) {
                Some(&(f, t)) => serde_json::json!({ "from": f, "to": t }),
                None => serde_json::json!({ "note": "the link is not in the stored edge list" }),
            };
            let (critical, when_removed) = match rerun {
                None => (true, serde_json::json!({
                    "reachable": false,
                    "result": "target unreachable when this link is removed",
                    "new_cost": serde_json::Value::Null,
                    "detour_increase": serde_json::Value::Null,
                })),
                Some(p2) => {
                    let increase = p2.cost - best.cost;
                    let beyond = p2.cost > best.cost * stretch + 1e-9;
                    (beyond, serde_json::json!({
                        "reachable": true,
                        "new_cost": p2.cost,
                        "detour_increase": increase,
                        "detour_path_nodes": p2.nodes,
                        "beyond_stretch_factor": beyond,
                    }))
                }
            };
            let usage = found.iter().filter(|p| p.links.contains(link_id)).count();
            critical_links.push(serde_json::json!({
                "link": link_id,
                "ends": ends,
                "used_by_paths_of_k": usage,
                "critical": critical,
                "when_removed": when_removed,
            }));
        }
        let single_points: Vec<u64> = best.links.iter().copied()
            .filter(|l| found.iter().all(|p| p.links.contains(l)))
            .collect();
        let criticality = serde_json::json!({
            "tested_link_count": critical_links.len(),
            "links": critical_links,
            "criticality_rule": "a link is critical when removing it makes the target unreachable, or the recomputed shortest path costs more than best_cost × stretch_factor",
            "single_point_among_found_paths": single_points,
            "single_point_note": if single_points.is_empty() {
                "no best-path link is on every path found".to_string()
            } else {
                format!("these link(s) are on every one of the {} path(s) found — a single point of failure among them, not a graph-wide proof", found.len())
            },
        });

        // deduplicated, sorted reasons for the links left out of this run (every run above reports the
        // same unusable link again; one line per reason is the list)
        let mut unusable_list: Vec<String> = unusable.into_iter().collect();
        unusable_list.sort();
        unusable_list.dedup();

        let k_phrase = if every_path {
            "every loopless path (the request named every path and no count; enumerated until none was left)".to_string()
        } else {
            format!("k = {k} shortest loopless paths")
        };
        let result = serde_json::json!({
            "action": "PathAnalysis",
            "request": {
                "path_type": path_type_label,
                "source_node_id": source_node_id,
                "target_node_id": target_node_id,
                "metric_requested": metric,
                "metric_used": metric_name,
                "metric_named_by_input": metric.is_some(),
                "requested_paths": requested_paths,
                "every_path_enumeration": every_path,
                "k_used": if every_path { serde_json::Value::Null } else { serde_json::json!(k) },
                "stretch_factor_requested": stretch_factor,
                "stretch_factor_used": stretch,
                "directed": directed,
                "directed_named_by_input": directed_was_named,
            },
            "cost": { "basis": cost_basis, "metric": metric_name },
            "graph": { "node_count": nodes.len(), "link_count": edges.len(), "walked_as": if directed { "directed" } else { "undirected (the stored links carry a direction but every existing measure walks them both ways; the default)" } },
            "best_path": { "nodes": best.nodes, "links": best.links, "cost": best.cost },
            "paths_found": paths_json,
            "k_used": if every_path { serde_json::Value::Null } else { serde_json::json!(k) },
            "k_found": found.len(),
            "k_note": if every_path {
                format!("the request names every path and states no count: every loopless path was enumerated until none was left — {} found, every one returned with nodes, links and cost", found.len())
            } else if found.len() < k {
                format!("only {} loopless path(s) exist from {} to {}; every one is returned", found.len(), source_node_id, target_node_id)
            } else if requested_paths.is_some() {
                format!("all {k} paths the input asked for were found")
            } else {
                format!("the input named no count: the method's {} shortest loopless paths were computed and all were found; a count goes in requested_paths", k)
            },
            "redundancy": redundancy,
            "criticality": criticality,
            "unusable_links": unusable_list,
            "unusable_note": "links with no usable cost for the chosen metric were left out of every run above; no default was substituted for a missing measurement",
            "basis": format!(
                "computed on the stored graph ({} node(s), {} link(s)): shortest path by Dijkstra on a binary heap with cost = {}; {} by Yen's algorithm, every one returned with nodes, links and cost; redundancy per alternative = link-disjointness and node-disjointness (endpoints excluded) against the best path within stretch factor {}; criticality per best-path link = exact Dijkstra recompute on the graph without that link, plus its use count over the paths found; walked as {}",
                nodes.len(), edges.len(), metric_name, k_phrase, stretch, if directed { "directed" } else { "undirected" },
            ),
        });
        let legacy: Vec<Vec<u64>> = found.iter().map(|p| p.nodes.clone()).collect();
        Ok((result, legacy))
    }
}

/// One path found on the stored graph: node ids in order, the link ids in path order, and the summed cost.
#[derive(Debug, Clone, PartialEq)]
struct FoundPath { nodes: Vec<u64>, links: Vec<u64>, cost: f64 }

/// f64 ordered for the binary heap. Every cost is validated finite before it enters, so the
/// `partial_cmp` fallback is never taken on real data (a NaN cannot reach a comparison).
#[derive(Debug, Clone, Copy, PartialEq)]
struct OrderedCost(f64);
impl Eq for OrderedCost {}
impl Ord for OrderedCost {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering { self.0.partial_cmp(&other.0).unwrap_or(std::cmp::Ordering::Equal) }
}
impl PartialOrd for OrderedCost {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(other)) }
}

fn map_net_edge_str(s: &str) -> NetworkEdgeType {
    match s {
        "TopologicallyConnected"  => NetworkEdgeType::TopologicallyConnected,
        "TransmitsTo"             => NetworkEdgeType::TransmitsTo,
        "RoutedThrough"           => NetworkEdgeType::RoutedThrough,
        "ConnectedViaSwitch"      => NetworkEdgeType::ConnectedViaSwitch,
        "ConnectedViaRouter"      => NetworkEdgeType::ConnectedViaRouter,
        "FirewalledBy"            => NetworkEdgeType::FirewalledBy,
        "LoadBalancedBy"          => NetworkEdgeType::LoadBalancedBy,
        "InSubnet"                => NetworkEdgeType::InSubnet,
        "InVLAN"                  => NetworkEdgeType::InVLAN,
        "InSecurityZone"          => NetworkEdgeType::InSecurityZone,
        "BGPPeersWith"            => NetworkEdgeType::BGPPeersWith,
        "AdvertisesPrefix"        => NetworkEdgeType::AdvertisesPrefix,
        "ServesOver"              => NetworkEdgeType::ServesOver,
        "DependsOnService"        => NetworkEdgeType::DependsOnService,
        "ResolvedBy"              => NetworkEdgeType::ResolvedBy,
        "AuthenticatedBy"         => NetworkEdgeType::AuthenticatedBy,
        "ForwardedBy"             => NetworkEdgeType::ForwardedBy,
        "TunneledThrough"         => NetworkEdgeType::TunneledThrough,
        "BlockedBy"               => NetworkEdgeType::BlockedBy,
        "PlacedIn3D"              => NetworkEdgeType::PlacedIn3D,
        "GeoReferenced"           => NetworkEdgeType::GeoReferenced,
        "CarriedByEM"             => NetworkEdgeType::CarriedByEM,
        "ImplementedByCode"       => NetworkEdgeType::ImplementedByCode,
        "ControlPlaneOf"          => NetworkEdgeType::ControlPlaneOf,
        "Affects"                 => NetworkEdgeType::Affects,
        "CausedBy"                => NetworkEdgeType::CausedBy,
        "Enables"                 => NetworkEdgeType::Enables,
        "TemporalPrecedes"        => NetworkEdgeType::TemporalPrecedes,
        "DerivedFrom"             => NetworkEdgeType::DerivedFrom,
        "PartOf"                  => NetworkEdgeType::PartOf,
        "SimilarTo"               => NetworkEdgeType::SimilarTo,
        _                         => NetworkEdgeType::Affects,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH CREATION
// ─────────────────────────────────────────────────────────────────────────────

/// 2026-12-18 (master prompt 0.13 B, extended to every judged pipeline): `CreateGraph` in two passes. With the judge off this entry builds the STRUCTURAL graph (no model
/// call) and keeps the creation's own input beside the graph, so the host's enrichment worker can ask for the judged pass (`EnrichGraph`). With the judge on nothing changes.
async fn create_graph(executor: &PipelineExecutor, analysis: NetworkAnalysisResult, project_id: u64, run_judge: bool) -> NetworkModalityOutput {
    let mut out = create_graph_into(executor, analysis, project_id, run_judge, None).await;
    if let Some(e) = graph_enrich::after_creation("network", out.success, out.graph_id, run_judge) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<NetworkModalityOutput, String> {
    let pending = graph_enrich::read_pending("network", graph_id)?;
    if !judge {
        return Ok(NetworkModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let NetworkModalityAction::CreateGraph { analysis, project_id, .. } = serde_json::from_value::<NetworkModalityAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a NetworkModalityAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("network", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(executor: &PipelineExecutor, analysis: NetworkAnalysisResult, project_id: u64, run_judge: bool, into_graph_id: Option<u64>) -> NetworkModalityOutput {
    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record's stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).
    let mut analysis = analysis;
    if run_judge {
        let _ = judge::fill_unknown_field("network:host_type_fill", &mut analysis.hosts, "host_type", &["Server", "Workstation", "Router", "Switch", "Firewall", "Printer", "IoT", "Phone", "Tablet", "LoadBalancer", "Hypervisor", "Container", "VirtualMachine"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("network:segment_type_fill", &mut analysis.network_segments, "segment_type", &["Corporate", "Guest", "IoT", "OT", "DMZ", "Management", "Cloud"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("network:overlay_type_fill", &mut analysis.overlay_networks, "overlay_type", &["VXLAN", "GENEVE", "GRE", "IPinIP", "WireGuard", "OpenVPN", "ServiceMesh"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
    }

    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    // 2026-12-17: these two lists have node types of their own
    supplied_records::typed(&[("as_paths", "ASPathNode"), ("network_segments", "NetworkSegmentNode")]);
    let supplied = supplied_records::records(&analysis, &["resilience_metrics", "processing_notes", "as_paths", "network_segments", "overlay_networks", "wireless_aps", "capture_timestamp", "capture_duration_sec", "total_bytes_captured"]);
    // 2026-12-19 (master prompt 0.13 B): a type the source did not state is judged in the judged pass. In the structural pass it waits for that pass; only a judged build
    // that got no label says "not stated".
    fn shown_type<T: std::fmt::Debug>(v: &T, judged: bool) -> String {
        if judged || not_stated::is_stated(v) { not_stated::shown(v) } else { graph_enrich::PENDING_LABEL.to_string() }
    }
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<NetworkGraphNode> = Vec::new();
    let mut edges: Vec<NetworkGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;

    // ── ROOT ──
    let root_id = node_id;
    nodes.push(NetworkGraphNode {
        node_id: root_id, node_type: NetworkNodeType::NetworkScene,
        content: format!("Network [{}]: hosts={} services={} flows={} subnets={} anomalies={}",
            not_stated::shown(&analysis.topology_type),
            analysis.total_host_count, analysis.total_service_count, analysis.total_flow_count,
            analysis.subnets.len(), analysis.anomalies.len()),
        materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: { let mut __kw: Vec<String> = vec!["network".into(), "topology".into()]; if not_stated::is_stated(&analysis.topology_type) { __kw.push(format!("{:?}", analysis.topology_type).to_lowercase()); } __kw },
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;

    // ── SUBNET NODES ──
    let mut subnet_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for sn in &analysis.subnets {
        let snid = node_id;
        nodes.push(NetworkGraphNode {
            node_id: snid, node_type: NetworkNodeType::SubnetNode,
            content: format!("Subnet {} {}: hosts={} gw={:?} vlan={:?} dmz={}",
                sn.name.as_deref().unwrap_or("?"), sn.cidr,
                sn.host_count, sn.gateway, sn.vlan_id, sn.is_dmz),
            cidr: Some(sn.cidr.clone()),
            is_internal: Some(!sn.is_dmz),
            materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/Subnet/{}", project_id, graph_id, sn.subnet_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: { let mut kw = vec!["subnet".into(), sn.cidr.clone()]; if let Some(ref n) = sn.name { kw.push(n.to_lowercase()); } kw },
            hotness_score: 0.0, ..Default::default()
        });
        // LIVE NODE EVENT (2026-10-19, additive — same pattern as 3D's
        // first real producer). Fire-and-forget, detached, never slows
        // real graph construction.
        {
            let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
            let ev_project_id = project_id;
            let ev_graph_id = graph_id;
            let ev_node_id = snid;
            tokio::spawn(async move {
                let client = reqwest::Client::new();
                if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": ev_project_id,
                        "modality": "network",
                        "graph_id": ev_graph_id,
                        "node_id": ev_node_id,
                        "related_node_id": serde_json::Value::Null,
                        "node_type": "SubnetNode",
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }
        edges.push(NetworkGraphEdge { edge_id, from_node: root_id, to_node: snid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        subnet_id_to_nid.insert(sn.subnet_id, snid);
        node_id += 1;
    }

    // ── VLAN NODES ──
    let mut vlan_id_to_nid: HashMap<u16, u64> = HashMap::new();
    for vlan in &analysis.vlans {
        let vnid = node_id;
        nodes.push(NetworkGraphNode {
            node_id: vnid, node_type: NetworkNodeType::VLANNode,
            content: format!("VLAN {}: {} hosts={} mgmt={} voice={}",
                vlan.vlan_id, vlan.name.as_deref().unwrap_or("?"), vlan.host_count, vlan.is_management, vlan.is_voice),
            materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/VLAN/{}", project_id, graph_id, vlan.vlan_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: { let mut kw = vec!["vlan".into(), format!("vlan{}", vlan.vlan_id)]; if let Some(ref n) = vlan.name { kw.push(n.to_lowercase()); } kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(NetworkGraphEdge { edge_id, from_node: root_id, to_node: vnid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // VLAN → subnets
        for sn_id in &vlan.subnet_ids {
            if let Some(&sn_nid) = subnet_id_to_nid.get(sn_id) {
                edges.push(NetworkGraphEdge { edge_id, from_node: vnid, to_node: sn_nid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        vlan_id_to_nid.insert(vlan.vlan_id, vnid);
        node_id += 1;
    }

    // ── SECURITY ZONE NODES ──
    let mut zone_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for zone in &analysis.security_zones {
        let znid = node_id;
        nodes.push(NetworkGraphNode {
            node_id: znid, node_type: NetworkNodeType::SecurityZoneNode,
            content: format!("Zone: {} [{}] subnets={} dmz={} internet={}", zone.name, not_stated::shown(&zone.trust_level), zone.subnet_ids.len(), zone.is_dmz, zone.is_internet_facing),
            is_internal: Some(zone.trust_level == TrustLevel::Internal || zone.trust_level == TrustLevel::Trusted),
            materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/Zone/{}", project_id, graph_id, zone.zone_id)),
            provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["security-zone".into(), zone.name.to_lowercase()]; if not_stated::is_stated(&zone.trust_level) { __kw.push(format!("{:?}", zone.trust_level).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(NetworkGraphEdge { edge_id, from_node: root_id, to_node: znid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Zone → subnets
        for sn_id in &zone.subnet_ids {
            if let Some(&sn_nid) = subnet_id_to_nid.get(sn_id) {
                edges.push(NetworkGraphEdge { edge_id, from_node: sn_nid, to_node: znid, edge_type: NetworkEdgeType::InSecurityZone, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        zone_id_to_nid.insert(zone.zone_id, znid);
        node_id += 1;
    }

    // ── HOST NODES ──
    let mut host_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for host in &analysis.hosts {
        let hnid = node_id;
        let primary_ip = host.ip_addresses.first().cloned().unwrap_or_default();
        nodes.push(NetworkGraphNode {
            node_id: hnid, node_type: NetworkNodeType::HostNode,
            content: format!("Host {}/{}: {} [{}] ports={} os={:?}", shown_type(&host.host_type, run_judge), not_stated::shown(&host.criticality), primary_ip, host.hostname.as_deref().unwrap_or("?"), host.open_ports.len(), host.os_guess.as_ref().map(|o| o.os_family.as_str()).unwrap_or("?")),
            ip_address: Some(primary_ip.clone()),
            host_type: (if not_stated::is_stated(&host.host_type) { Some(format!("{:?}",host.host_type)) } else { None }),
            criticality: (if not_stated::is_stated(&host.criticality) { Some(format!("{:?}",host.criticality)) } else { None }),
            geo_location: host.geo_location,
            asn: host.asn,
            is_internal: Some(host.is_internal),
            materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/Host/{}", project_id, graph_id, host.host_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: {
                let mut kw: Vec<String> = vec!["host".into()]; if not_stated::is_stated(&host.host_type) { kw.push(format!("{:?}",host.host_type).to_lowercase()); };
                kw.push(primary_ip.clone());
                if let Some(ref hn) = host.hostname { kw.push(hn.to_lowercase()); }
                kw
            },
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(NetworkGraphEdge { edge_id, from_node: root_id, to_node: hnid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Host → subnet
        if let Some(sn_id) = host.subnet_id {
            if let Some(&sn_nid) = subnet_id_to_nid.get(&sn_id) {
                edges.push(NetworkGraphEdge { edge_id, from_node: hnid, to_node: sn_nid, edge_type: NetworkEdgeType::InSubnet, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        // 2026-12-16: a host with no stated subnet is placed by the definition itself, address inside prefix
        if host.subnet_id.is_none() {
            let prefixes: Vec<(u64, &str)> = analysis.subnets.iter().map(|s| (s.subnet_id, s.cidr.as_str())).collect();
            let mut placed = std::collections::HashSet::new();
            for (address, sn_id, block) in cidr::members(&host.ip_addresses, &prefixes) {
                let Some(&sn_nid) = subnet_id_to_nid.get(&sn_id) else { continue };
                if !placed.insert(sn_nid) { continue; }
                let properties = HashMap::from([("basis".to_string(), serde_json::json!(format!("{address} is inside {block} (longest matching prefix; no subnet was stated for the host)")))]);
                edges.push(NetworkGraphEdge { edge_id, from_node: hnid, to_node: sn_nid, edge_type: NetworkEdgeType::InSubnet, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                edge_id += 1;
            }
        }
        // Cross-modal: geo-referenced host → geospatial (117)
        if host.geo_location.is_some() {
            edges.push(NetworkGraphEdge { edge_id, from_node: hnid, to_node: hnid, edge_type: NetworkEdgeType::GeoReferenced, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("geospatial")); p }, ..Default::default() });
            edge_id += 1;
        }
        host_id_to_nid.insert(host.host_id, hnid);
        node_id += 1;
    }

    // ── TRAFFIC COUNTS (2026-12-03) ── bytes on each counted host node; the protocol shares are stated on the scene node
    for t in &analysis.top_talkers {
        for n in nodes.iter_mut().filter(|n| matches!(n.node_type, NetworkNodeType::HostNode) && n.ip_address.as_deref() == Some(t.ip_address.as_str())) {
            n.bytes = Some(t.total_bytes);
            n.content.push_str(&format!(" traffic: sent={} received={} packets={} flows={} to={}", t.bytes_out, t.bytes_in, t.total_packets, t.total_flows, t.top_destinations.join(",")));
        }
        // the measured traffic of one address as a node of its own, under its host where there is one (2026-12-17)
        let parent = nodes.iter().find(|n| matches!(n.node_type, NetworkNodeType::HostNode) && n.ip_address.as_deref() == Some(t.ip_address.as_str())).map(|n| n.node_id).unwrap_or(root_id);
        let tnid = node_id;
        node_id += 1;
        nodes.push(NetworkGraphNode {
            node_id: tnid, node_type: NetworkNodeType::TopTalkerNode,
            content: format!("Traffic of {}: {} bytes ({} sent, {} received), {} packets, {} flows; to {}; protocols {}", t.ip_address, t.total_bytes, t.bytes_out, t.bytes_in, t.total_packets, t.total_flows, t.top_destinations.join(","), t.top_protocols.join(",")),
            ip_address: Some(t.ip_address.clone()),
            bytes: Some(t.total_bytes),
            materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/TopTalker/{}", project_id, graph_id, t.ip_address)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["traffic".into(), t.ip_address.clone()],
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(NetworkGraphEdge { edge_id, from_node: parent, to_node: tnid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
    }
    if !analysis.protocol_distribution.is_empty() {
        let shares = analysis.protocol_distribution.iter().map(|p| format!("{} bytes={} flows={}", p.protocol, p.byte_count, p.flow_count)).collect::<Vec<_>>().join("; ");
        if let Some(root) = nodes.iter_mut().find(|n| n.node_id == root_id) {
            root.content.push_str(&format!(" protocols: {shares}"));
        }
    }

    // ── ROUTER NODES ──
    for router in &analysis.routers {
        if let Some(&host_nid) = host_id_to_nid.get(&router.host_id) {
            let rnid = node_id;
            nodes.push(NetworkGraphNode {
                node_id: rnid, node_type: NetworkNodeType::RouterNode,
                content: format!("Router: protocols={:?} bgp_as={:?} ifaces={} fwdtbl={:?}",
                    router.routing_protocols.iter().map(|p| format!("{:?}", p)).collect::<Vec<_>>().join(","),
                    router.bgp_as, router.interface_count, router.forwarding_table_size),
                asn: router.bgp_as,
                materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/Router/{}", project_id, graph_id, router.router_id)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["router".into(), "routing".into()],
                hotness_score: 0.0, ..Default::default()
            });
            edges.push(NetworkGraphEdge { edge_id, from_node: host_nid, to_node: rnid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1; node_id += 1;
        }
    }

    // ── SWITCH NODES ──
    for sw in &analysis.switches {
        if let Some(&host_nid) = host_id_to_nid.get(&sw.host_id) {
            let swnid = node_id;
            nodes.push(NetworkGraphNode {
                node_id: swnid, node_type: NetworkNodeType::SwitchNode,
                content: format!("Switch: ports={} vlans={} l3={} vendor={:?}",
                    sw.port_count, sw.vlan_count, sw.is_l3, sw.vendor.as_deref().unwrap_or("?")),
                materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/Switch/{}", project_id, graph_id, sw.switch_id)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["switch".into(), "l2".into()], hotness_score: 0.0, ..Default::default()
            });
            edges.push(NetworkGraphEdge { edge_id, from_node: host_nid, to_node: swnid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1; node_id += 1;
        }
    }

    // ── FIREWALL NODES ──
    for fw in &analysis.firewalls {
        if let Some(&host_nid) = host_id_to_nid.get(&fw.host_id) {
            let fwnid = node_id;
            nodes.push(NetworkGraphNode {
                node_id: fwnid, node_type: NetworkNodeType::FirewallNode,
                content: format!("Firewall: rules={} nat={} vpn={} vendor={:?}",
                    fw.rule_count, fw.nat_rules, fw.vpn_tunnels, fw.vendor.as_deref().unwrap_or("?")),
                materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/Firewall/{}", project_id, graph_id, fw.fw_id)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["firewall".into(), "security".into()], hotness_score: 0.0, ..Default::default()
            });
            edges.push(NetworkGraphEdge { edge_id, from_node: host_nid, to_node: fwnid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
            // Firewall protects zones
            for zone_id in &fw.protected_zones {
                if let Some(&zone_nid) = zone_id_to_nid.get(zone_id) {
                    edges.push(NetworkGraphEdge { edge_id, from_node: fwnid, to_node: zone_nid, edge_type: NetworkEdgeType::FirewalledBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                    edge_id += 1;
                }
            }
            node_id += 1;
        }
    }

    // ── SERVICE NODES ──
    let mut svc_id_to_nid: HashMap<u64, u64> = HashMap::new();
    for svc in &analysis.services {
        let svnid = node_id;
        nodes.push(NetworkGraphNode {
            node_id: svnid, node_type: NetworkNodeType::ServiceNode,
            content: format!("Service: {} {}/{}:{} tls={} auth={} health={} rps={:?}", svc.name, not_stated::shown(&svc.application_protocol), svc.protocol_str(), svc.port, svc.tls_enabled, svc.auth_required, not_stated::shown(&svc.health_status), svc.request_rate_per_sec.map(|r| format!("{:.1}", r))),
            service_name: Some(svc.name.clone()),
            port: Some(svc.port),
            protocol: Some(format!("{:?}", svc.protocol)),
            health_status: (if not_stated::is_stated(&svc.health_status) { Some(format!("{:?}",svc.health_status)) } else { None }),
            is_internal: Some(!svc.is_exposed_externally),
            materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/Service/{}", project_id, graph_id, svc.service_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: {
                let mut kw: Vec<String> = vec!["service".into(), svc.name.to_lowercase()]; if not_stated::is_stated(&svc.application_protocol) { kw.push(format!("{:?}",svc.application_protocol).to_lowercase()); };
                if svc.is_exposed_externally { kw.push("external".into()); }
                kw
            },
            hotness_score: 0.0,
            ..Default::default()
        });
        // Service → host
        if let Some(&h_nid) = host_id_to_nid.get(&svc.host_id) {
            edges.push(NetworkGraphEdge { edge_id, from_node: h_nid, to_node: svnid, edge_type: NetworkEdgeType::ServesOver, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
        edges.push(NetworkGraphEdge { edge_id, from_node: root_id, to_node: svnid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Cross-modal: service → code (101)
        edges.push(NetworkGraphEdge { edge_id, from_node: svnid, to_node: svnid, edge_type: NetworkEdgeType::ImplementedByCode, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("code")); p }, ..Default::default() });
        edge_id += 1;
        svc_id_to_nid.insert(svc.service_id, svnid);
        node_id += 1;
    }

    // ── SERVICE DEPENDENCY EDGES ──
    for dep in &analysis.service_dependencies {
        if let (Some(&up_nid), Some(&down_nid)) = (svc_id_to_nid.get(&dep.upstream_service_id), svc_id_to_nid.get(&dep.downstream_service_id)) {
            edges.push(NetworkGraphEdge {
                edge_id, from_node: down_nid, to_node: up_nid,
                edge_type: NetworkEdgeType::DependsOnService, weight: 1.0,   /* 2026-11-26: the 0.7 weight for non-critical dependencies was an invented constant — criticality is the `is_critical` fact on the edge */
                provenance: EdgeProvenance::DerivedFromPrompt, version: 1,
                properties: {
                    let mut p = HashMap::new();
                    p.insert("is_critical".into(), serde_json::json!(dep.is_critical));
                    p.insert("dep_type".into(), serde_json::json!(format!("{:?}", dep.dependency_type)));
                    if let Some(lat) = dep.avg_latency_ms { p.insert("avg_latency_ms".into(), serde_json::json!(lat)); }
                    p
                },
                ..Default::default()
            });
            edge_id += 1;
            // the dependency itself as a node, so what is stated about it can be found and linked to (2026-12-17); the direct edge above is kept
            let dnid = node_id;
            node_id += 1;
            nodes.push(NetworkGraphNode {
                node_id: dnid, node_type: NetworkNodeType::ServiceDependencyNode,
                content: format!("Service {} depends on service {}: {:?}, critical={}{}", dep.downstream_service_id, dep.upstream_service_id, dep.dependency_type, serde_json::json!(dep.is_critical), dep.avg_latency_ms.map(|l| format!(", average latency {l} ms")).unwrap_or_default()),
                materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/ServiceDependency/{}-{}", project_id, graph_id, dep.downstream_service_id, dep.upstream_service_id)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["service".into(), "dependency".into()],
                hotness_score: 0.0,
                ..Default::default()
            });
            for (from, to) in [(down_nid, dnid), (dnid, up_nid)] {
                edges.push(NetworkGraphEdge { edge_id, from_node: from, to_node: to, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
    }

    // ── BGP PEER NODES ──
    for peer in &analysis.bgp_peers {
        let pnid = node_id;
        nodes.push(NetworkGraphNode {
            node_id: pnid, node_type: NetworkNodeType::BGPPeerNode,
            content: format!("BGP Peer: {}/{} → {}/{} state={:?} rx_pfx={} tx_pfx={}",
                peer.local_ip, peer.local_as, peer.peer_ip, peer.peer_as,
                peer.state, peer.prefixes_received, peer.prefixes_sent),
            ip_address: Some(peer.peer_ip.clone()),
            asn: Some(peer.peer_as),
            materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/BGPPeer/{}", project_id, graph_id, peer.peer_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["bgp".into(), "peer".into(), format!("AS{}", peer.peer_as)],
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(NetworkGraphEdge { edge_id, from_node: root_id, to_node: pnid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Find local router and link BGPPeersWith
        for router in &analysis.routers {
            if let Some(bgp_as) = router.bgp_as {
                if bgp_as == peer.local_as {
                    if let Some(&router_host_nid) = host_id_to_nid.get(&router.host_id) {
                        edges.push(NetworkGraphEdge { edge_id, from_node: router_host_nid, to_node: pnid, edge_type: NetworkEdgeType::BGPPeersWith, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        edge_id += 1;
                    }
                }
            }
        }
        node_id += 1;
    }

    // ── FLOW PATH NODES (sample top 50 flows) ──
    for flow in analysis.flow_paths.iter() { // all items kept (no-cap doctrine, 2026-11-06 sweep; was a first-N cut)
        let fnid = node_id;
        nodes.push(NetworkGraphNode {
            node_id: fnid, node_type: NetworkNodeType::FlowPathNode,
            content: format!("Flow: {}:{} → {}:{} {:?} bytes={} dir={:?} enc={}",
                flow.src_ip, flow.src_port.unwrap_or(0), flow.dst_ip, flow.dst_port.unwrap_or(0),
                flow.protocol, flow.bytes, flow.flow_direction, flow.is_encrypted),
            ip_address: Some(flow.src_ip.clone()),
            port: flow.dst_port,
            protocol: Some(format!("{:?}", flow.protocol)),
            bytes: Some(flow.bytes),
            materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/Flow/{}", project_id, graph_id, flow.flow_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["flow".into(), format!("{:?}", flow.protocol).to_lowercase(), format!("{:?}", flow.flow_direction).to_lowercase()],
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(NetworkGraphEdge { edge_id, from_node: root_id, to_node: fnid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Src host → flow
        if let Some(src_host) = analysis.hosts.iter().find(|h| h.ip_addresses.contains(&flow.src_ip)) {
            if let Some(&sh_nid) = host_id_to_nid.get(&src_host.host_id) {
                edges.push(NetworkGraphEdge { edge_id, from_node: sh_nid, to_node: fnid, edge_type: NetworkEdgeType::TransmitsTo, weight: (flow.bytes as f32 / 1_000_000.0).min(1.0), provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── ANOMALY NODES ──
    for anomaly in &analysis.anomalies {
        let anid = node_id;
        nodes.push(NetworkGraphNode {
            node_id: anid, node_type: NetworkNodeType::AnomalyNode,
            content: format!("Anomaly {:?} [{:?}]: {}", anomaly.anomaly_type, anomaly.severity, anomaly.description),
            materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/Anomaly/{}", project_id, graph_id, anomaly.anomaly_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["anomaly".into(), format!("{:?}", anomaly.anomaly_type).to_lowercase()],
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(NetworkGraphEdge { edge_id, from_node: root_id, to_node: anid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Anomaly → affected hosts
        for &affected_hid in &anomaly.affected_host_ids {
            if let Some(&h_nid) = host_id_to_nid.get(&affected_hid) {
                edges.push(NetworkGraphEdge { edge_id, from_node: anid, to_node: h_nid, edge_type: NetworkEdgeType::Affects, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── CLOUD VPC NODES ──
    for vpc in &analysis.cloud_vpcs {
        let vnid = node_id;
        nodes.push(NetworkGraphNode {
            node_id: vnid, node_type: NetworkNodeType::CloudVPCNode,
            content: format!("CloudVPC [{}] {}: {} region={} subnets={} hosts={}",
                vpc.cloud_provider, vpc.vpc_identifier, vpc.cidr_blocks.first().unwrap_or(&"?".to_string()), vpc.region, vpc.subnet_count, vpc.host_count),
            materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/VPC/{}", project_id, graph_id, vpc.vpc_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["cloud".into(), "vpc".into(), vpc.cloud_provider.to_lowercase(), vpc.region.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(NetworkGraphEdge { edge_id, from_node: root_id, to_node: vnid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── K8s SERVICE NODES ──
    for k8s_svc in &analysis.kubernetes_services {
        let knid = node_id;
        nodes.push(NetworkGraphNode {
            node_id: knid, node_type: NetworkNodeType::K8sServiceNode,
            content: format!("K8sService [{:?}] {}/{}: clusterIP={:?} pods={} endpoints={}",
                k8s_svc.service_type, k8s_svc.namespace, k8s_svc.name,
                k8s_svc.cluster_ip, k8s_svc.pod_count, k8s_svc.endpoint_count),
            ip_address: k8s_svc.cluster_ip.clone().or_else(|| k8s_svc.external_ip.clone()),
            service_name: Some(k8s_svc.name.clone()),
            materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/K8sSvc/{}", project_id, graph_id, k8s_svc.service_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["kubernetes".into(), "k8s".into(), k8s_svc.name.to_lowercase(), k8s_svc.namespace.to_lowercase()],
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(NetworkGraphEdge { edge_id, from_node: root_id, to_node: knid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): TOPOLOGY from exact identifiers the analysis carries. `InVLAN` subnet → VLAN (`Subnet.vlan_id` matches a VLAN node). `ConnectedViaRouter` router → each subnet whose CIDR string equals an entry of `Router.connected_subnets` (exact string match; unmatched entries are not guessed), and `TopologicallyConnected` between every pair of subnets that share such a router (one edge per pair, router id on the edge). `ConnectedViaSwitch` / `LoadBalancedBy` / `AdvertisesPrefix` need port/host membership products the analysis does not carry as ids (triage).
    {
        // I6 (EDITED 2026-11-25): CANONICAL CIDR — "10.0.0.5/24", "10.0.0.0/24" and " 10.0.0.0/24 " are the same network; IPv4/IPv6 parsed, host bits masked, re-printed. A string that does not parse as CIDR is kept verbatim (exact) and is the only case that still needs string equality.
        fn canon_cidr(c: &str) -> String {
            let c = c.trim(); let Some((a, l)) = c.split_once('/') else { return c.to_string() }; let Ok(len) = l.trim().parse::<u32>() else { return c.to_string() };
            if let Ok(v4) = a.trim().parse::<std::net::Ipv4Addr>() { if len <= 32 { let m: u32 = if len == 0 { 0 } else { u32::MAX << (32 - len) }; return format!("{}/{}", std::net::Ipv4Addr::from(u32::from(v4) & m), len); } }
            if let Ok(v6) = a.trim().parse::<std::net::Ipv6Addr>() { if len <= 128 { let m: u128 = if len == 0 { 0 } else { u128::MAX << (128 - len) }; return format!("{}/{}", std::net::Ipv6Addr::from(u128::from(v6) & m), len); } }
            c.to_string()
        }
        let cidr_nid: HashMap<String, u64> = analysis.subnets.iter().filter_map(|sn| subnet_id_to_nid.get(&sn.subnet_id).map(|n| (canon_cidr(&sn.cidr), *n))).collect();
        for sn in &analysis.subnets { if let (Some(v), Some(&sn_nid)) = (sn.vlan_id, subnet_id_to_nid.get(&sn.subnet_id)) { if let Some(&vn) = vlan_id_to_nid.get(&v) {
            edges.push(NetworkGraphEdge { edge_id, from_node: sn_nid, to_node: vn, edge_type: NetworkEdgeType::InVLAN, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
        } } }
        for r in &analysis.routers {
            let needle = format!("/Router/{}", r.router_id);
            let Some(rn) = nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&needle))).map(|n| n.node_id) else { continue };
            let subs: Vec<u64> = r.connected_subnets.iter().filter_map(|c| cidr_nid.get(&canon_cidr(c)).copied()).collect();
            for sn in &subs { edges.push(NetworkGraphEdge { edge_id, from_node: rn, to_node: *sn, edge_type: NetworkEdgeType::ConnectedViaRouter, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1; }
            for i in 0..subs.len() { for j in (i + 1)..subs.len() {
                edges.push(NetworkGraphEdge { edge_id, from_node: subs[i], to_node: subs[j], edge_type: NetworkEdgeType::TopologicallyConnected, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: { let mut p = HashMap::new(); p.insert("via_router_id".into(), serde_json::json!(r.router_id)); p }, ..Default::default() }); edge_id += 1;
            } }
        }
        // 2026-12-02: routing entries, flow hops and load balancers were in the analysis and never graphed. Each edge is a stated row.
        let by_path = |nodes: &Vec<NetworkGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        let new_node = |nodes: &mut Vec<NetworkGraphNode>, node_id: &mut u64, node_type: NetworkNodeType, content: String, path: String| -> u64 {
            let id = *node_id;
            *node_id += 1;
            nodes.push(NetworkGraphNode { node_id: id, node_type, content, materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/{}", project_id, graph_id, path)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["network".into()], hotness_score: 0.0, ..Default::default() });
            id
        };
        let link = |edges: &mut Vec<NetworkGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: NetworkEdgeType, properties: HashMap<String, serde_json::Value>| {
            edges.push(NetworkGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        // AdvertisesPrefix: a dynamic-protocol route that names its origin router
        let mut prefix_nid: HashMap<String, u64> = cidr_nid.clone();
        for re in &analysis.routing_entries {
            if !matches!(re.protocol, RoutingProtocol::OSPF | RoutingProtocol::OSPFv3 | RoutingProtocol::IS_IS | RoutingProtocol::BGP | RoutingProtocol::EIGRP | RoutingProtocol::RIP | RoutingProtocol::RIPng) { continue; }
            let Some(router) = re.origin_router_id.and_then(|id| by_path(&nodes, format!("/Router/{id}"))) else { continue };
            let key = canon_cidr(&re.prefix);
            let target = match prefix_nid.get(&key) {
                Some(&n) => n,
                None => {
                    let n = new_node(&mut nodes, &mut node_id, NetworkNodeType::RoutingEntryNode, format!("Prefix {key}"), format!("Prefix/{}", re.entry_id));
                    link(&mut edges, &mut edge_id, root_id, n, NetworkEdgeType::Contains, HashMap::new());
                    prefix_nid.insert(key.clone(), n);
                    n
                }
            };
            let mut p = HashMap::new();
            p.insert("protocol".to_string(), serde_json::json!(format!("{:?}", re.protocol)));
            p.insert("next_hop".to_string(), serde_json::json!(re.next_hop));
            link(&mut edges, &mut edge_id, router, target, NetworkEdgeType::AdvertisesPrefix, p);
        }
        // ForwardedBy: each hop a flow path states, in order
        let mut hop_nid: HashMap<String, u64> = HashMap::new();
        for h in &analysis.hosts { if let Some(&n) = host_id_to_nid.get(&h.host_id) { for ip in &h.ip_addresses { hop_nid.insert(ip.clone(), n); } } }
        for flow in &analysis.flow_paths {
            let Some(fnode) = by_path(&nodes, format!("/Flow/{}", flow.flow_id)) else { continue };
            for (order, hop) in flow.hops.iter().enumerate() {
                let target = match hop_nid.get(hop) {
                    Some(&n) => n,
                    None => {
                        let n = new_node(&mut nodes, &mut node_id, NetworkNodeType::RouterNode, format!("Hop {hop}"), format!("Hop/{hop}"));
                        link(&mut edges, &mut edge_id, root_id, n, NetworkEdgeType::Contains, HashMap::new());
                        hop_nid.insert(hop.clone(), n);
                        n
                    }
                };
                let mut p = HashMap::new();
                p.insert("hop_order".to_string(), serde_json::json!(order + 1));
                link(&mut edges, &mut edge_id, fnode, target, NetworkEdgeType::ForwardedBy, p);
            }
        }
        // RoutedThrough (2026-12-03): a routing entry states the next hop of its prefix
        for re in &analysis.routing_entries {
            if re.next_hop.is_empty() { continue; }
            let key = canon_cidr(&re.prefix);
            let from = match prefix_nid.get(&key) {
                Some(&n) => n,
                None => {
                    let n = new_node(&mut nodes, &mut node_id, NetworkNodeType::RoutingEntryNode, format!("Prefix {key}"), format!("Prefix/{}", re.entry_id));
                    link(&mut edges, &mut edge_id, root_id, n, NetworkEdgeType::Contains, HashMap::new());
                    prefix_nid.insert(key.clone(), n);
                    n
                }
            };
            let hop = match hop_nid.get(&re.next_hop) {
                Some(&n) => n,
                None => {
                    let n = new_node(&mut nodes, &mut node_id, NetworkNodeType::RouterNode, format!("Hop {}", re.next_hop), format!("Hop/{}", re.next_hop));
                    link(&mut edges, &mut edge_id, root_id, n, NetworkEdgeType::Contains, HashMap::new());
                    hop_nid.insert(re.next_hop.clone(), n);
                    n
                }
            };
            let mut p = HashMap::new();
            p.insert("protocol".to_string(), serde_json::json!(format!("{:?}", re.protocol)));
            p.insert("best".to_string(), serde_json::json!(re.is_best));
            link(&mut edges, &mut edge_id, from, hop, NetworkEdgeType::RoutedThrough, p);
        }
        // LoadBalancedBy: a service whose host holds one of the balancer's virtual IPs
        for lb in &analysis.load_balancers {
            let n = new_node(&mut nodes, &mut node_id, NetworkNodeType::LoadBalancerNode, format!("Load balancer {} {:?} vips={}", lb.lb_id, lb.algorithm, lb.virtual_ips.join(",")), format!("LoadBalancer/{}", lb.lb_id));
            link(&mut edges, &mut edge_id, root_id, n, NetworkEdgeType::Contains, HashMap::new());
            for svc in &analysis.services {
                let fronted = analysis.hosts.iter().any(|h| h.host_id == svc.host_id && h.ip_addresses.iter().any(|ip| lb.virtual_ips.contains(ip)));
                if !fronted { continue; }
                if let Some(&s) = svc_id_to_nid.get(&svc.service_id) { link(&mut edges, &mut edge_id, s, n, NetworkEdgeType::LoadBalancedBy, HashMap::new()); }
            }
        }
    }

    // EncapsulatedIn (2026-12-03): the inner address pair → the outer tunnel endpoints it was carried between
    {
        let mut pair_nid: HashMap<String, u64> = HashMap::new();
        for e in &analysis.encapsulations {
            let mut ends = [0u64; 2];
            for (slot, (role, a, b)) in [("Inner", &e.inner_src, &e.inner_dst), ("Tunnel", &e.outer_src, &e.outer_dst)].into_iter().enumerate() {
                let key = format!("{role}/{a}-{b}");
                ends[slot] = match pair_nid.get(&key) {
                    Some(&n) => n,
                    None => {
                        let n = node_id;
                        node_id += 1;
                        nodes.push(NetworkGraphNode { node_id: n, node_type: if role == "Tunnel" { NetworkNodeType::OverlayNetworkNode } else { NetworkNodeType::FlowPathNode }, content: format!("{role} pair {a} -> {b}"), materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/{key}", project_id, graph_id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["network".into(), "tunnel".into()], hotness_score: 0.0, ..Default::default() });
                        edges.push(NetworkGraphEdge { edge_id, from_node: root_id, to_node: n, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        edge_id += 1;
                        pair_nid.insert(key, n);
                        n
                    }
                };
            }
            let mut properties = HashMap::new();
            properties.insert("kind".to_string(), serde_json::json!(e.kind));
            properties.insert("packets".to_string(), serde_json::json!(e.packets));
            edges.push(NetworkGraphEdge { edge_id, from_node: ends[0], to_node: ends[1], edge_type: NetworkEdgeType::EncapsulatedIn, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_id += 1;
        }
    }

    // HOST CLASSES and SECURITY ZONES the model proposes (2026-12-16), each already confirmed by a strength-N yes/no inside its labeller. Gated on the judge flag: no model call otherwise.
    // The host node keeps the type and criticality the source stated; the judged ones are added beside them in its content and keywords, never over them. A subnet the source already
    // places in a stated zone is left alone; any other gets a SecurityZoneNode made for the zone name (one per name), the subnet joined to it by InSecurityZone.
    if run_judge && !analysis.hosts.is_empty() {
        for (host_id, host_type, criticality) in executor.classify_hosts_llm(&analysis.hosts).await {
            let (Some(&hnid), Some(host)) = (host_id_to_nid.get(&host_id), analysis.hosts.iter().find(|h| h.host_id == host_id)) else { continue };
            let (stated_t, stated_c, judged_t, judged_c) = (format!("{:?}", host.host_type), format!("{:?}", host.criticality), format!("{:?}", host_type), format!("{:?}", criticality));
            let mut said: Vec<String> = Vec::new();
            if judged_t != "Unknown" && judged_t != stated_t { said.push(if stated_t == "Unknown" { format!("judged host type {judged_t}") } else { format!("judged host type {judged_t}; the source states {stated_t}") }); }
            if judged_c != "Unknown" && judged_c != stated_c { said.push(if stated_c == "Unknown" { format!("judged criticality {judged_c}") } else { format!("judged criticality {judged_c}; the source states {stated_c}") }); }
            if said.is_empty() { continue; }
            if let Some(n) = nodes.iter_mut().find(|n| n.node_id == hnid) {
                n.content.push_str(&format!(" | {} (model-proposed, voted)", said.join("; ")));
                // a keyword only for what was actually judged: an Unknown is no keyword
                let mut judged_keywords: Vec<String> = Vec::new();
                if judged_t != "Unknown" { judged_keywords.push(format!("judged-{}", judged_t.to_lowercase())); }
                if judged_c != "Unknown" { judged_keywords.push(format!("judged-criticality-{}", judged_c.to_lowercase())); }
                for k in judged_keywords { if !n.keywords.contains(&k) { n.keywords.push(k); } }
            }
        }
    }
    // 2026-12-19 (master prompt 0.13 B): the security-zone nodes the model proposes (each voted) are made in this block, as before (HOOK 2 below is shown them), but under
    // shadow ids (`graph_enrich::SHADOW_BASE`). Numbered inside the build they would shift the ids of the supplied records in the judged build — the judged pass could then
    // not line its nodes up with the stored graph. At the end of the build they are numbered after every structural node, and every edge that names one follows.
    let mut judged_zones: Vec<NetworkGraphNode> = Vec::new();
    if run_judge && !analysis.subnets.is_empty() {
        let in_stated_zone: std::collections::HashSet<u64> = analysis.security_zones.iter().flat_map(|z| z.subnet_ids.iter().copied()).collect();
        let mut proposed_zone_nid: HashMap<String, u64> = HashMap::new();
        for (subnet_id, zone_name, trust) in executor.identify_security_zones_llm(&analysis.subnets, &analysis.hosts).await {
            let Some(&sn_nid) = subnet_id_to_nid.get(&subnet_id) else { continue };
            if in_stated_zone.contains(&subnet_id) || zone_name.trim().is_empty() { continue; }
            let key = zone_name.trim().to_lowercase();
            let znid = match proposed_zone_nid.get(&key) {
                Some(&z) => z,
                None => {
                    let index = judged_zones.len();
                    let z = graph_enrich::SHADOW_BASE + index as u64;
                    judged_zones.push(NetworkGraphNode {
                        node_id: z, node_type: NetworkNodeType::SecurityZoneNode,
                        content: format!("Zone: {} [{:?}] (model-proposed, voted)", zone_name.trim(), trust),
                        is_internal: Some(matches!(trust, TrustLevel::Internal | TrustLevel::Trusted)),
                        materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/Zone/proposed-{}", project_id, graph_id, index)),
                        provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                        keywords: vec!["security-zone".into(), "model-proposed".into(), key.clone(), format!("{:?}", trust).to_lowercase()],
                        hotness_score: 0.0, ..Default::default()
                    });
                    edges.push(NetworkGraphEdge { edge_id, from_node: root_id, to_node: z, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, ..Default::default() });
                    edge_id += 1;
                    proposed_zone_nid.insert(key, z);
                    z
                }
            };
            edges.push(NetworkGraphEdge { edge_id, from_node: sn_nid, to_node: znid, edge_type: NetworkEdgeType::InSecurityZone, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── HOOK 1: OnGraphCreated ──
    let mut save_error: Option<String> = None;
    let created_save = executor.save_graph(&NetworkGraph { graph_id, project_id, source_description: analysis.source_description.clone(), nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id, state: GraphStateType::Created, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, zero_shot_relations: vec![], zero_shot_rejected: vec![], version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }] });
    if let Err(e) = created_save {
        eprintln!("network create_graph: initial save_graph failed for graph {}: {e}", graph_id);
        save_error.get_or_insert(format!("initial save_graph: {e}"));
    }

    // ── HOOK 2: OnInferRelationships ──
    // 2026-12-18 (master prompt 0.13 B): every proposed relation is voted on, so the structural pass proposes none. The judged pass adds them (`EnrichGraph`), as the edge
    // this block makes.
    // 2026-12-19 (master prompt 0.13 B): the security-zone nodes made under shadow ids are part of what HOOK 2 is shown, as they were when they were numbered inside the build
    let mut hook_nodes = nodes.clone();
    hook_nodes.extend(judged_zones.iter().cloned());
    let (inferred, zs) = if run_judge { executor.infer_semantic_relationships_validated(&hook_nodes).await } else { Default::default() };
    let (zs_accepted, zs_rejected) = (zs.accepted, zs.rejected);
    let valid: std::collections::HashSet<u64> = hook_nodes.iter().map(|n| n.node_id).collect();
    for (from, to, etype, reason) in inferred {
        if valid.contains(&from) && valid.contains(&to) && from != to {
            edges.push(NetworkGraphEdge {
                edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0,
                provenance: EdgeProvenance::DerivedFromHook, version: 1,
                properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p },
                ..Default::default()
            });
            edge_id += 1;
        }
    }

    // ── HOOK 3: OnEdgeCompletion → hotness update ──
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes {
        if let Some(&d) = deg.get(&n.node_id) {
            let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.15) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */
        }
    }

    // 2026-12-19 (master prompt 0.13 B): the structural pass states of itself what it is — created, no judgement asked, the judged pass queued. The judged pass's merge
    // then takes the judged graph's state and keeps both passes' history lines and notes.
    let mut final_graph = NetworkGraph {
        graph_id, project_id, source_description: analysis.source_description,
        nodes, edges, root_node_id: root_id,
        state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created },
        state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }],
        created_at: now.clone(), updated_at: now.clone(), version: 1,
        zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected,
        version_notes: vec![VersionNote { version: 1, note: if run_judge { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }],
    };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_error.get_or_insert(format!("supplied records not drawn: {e}"));
    }
    // 2026-12-19 (master prompt 0.13 B): the security-zone nodes are numbered HERE, after every structural node (also the supplied records just drawn, which number theirs
    // after the greatest id), so they never shift the id of a node the structural build makes and the judged pass lines its nodes up with the stored graph. Every edge end
    // that named a shadow id follows its node.
    if !judged_zones.is_empty() {
        let mut next_node = final_graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
        let mut follows: HashMap<u64, u64> = HashMap::new();
        for n in &mut judged_zones {
            follows.insert(n.node_id, next_node);
            n.node_id = next_node;
            next_node += 1;
        }
        for e in &mut final_graph.edges {
            if let Some(&id) = follows.get(&e.from_node) { e.from_node = id; }
            if let Some(&id) = follows.get(&e.to_node) { e.to_node = id; }
        }
        final_graph.nodes.append(&mut judged_zones);
    }
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("network create_graph: final save_graph failed for graph {}: {e}", final_graph.graph_id);
        save_error.get_or_insert(format!("final save_graph: {e}"));
    }
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under the creation's own id, so nothing above touched the stored graph; the
    // rebuilt graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        let built_as = final_graph.graph_id;
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            Ok(rebuilt) => graph_enrich::finish("network", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => NetworkModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error, ..Default::default() },
            Err(e) => NetworkModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = persist_network_graph(&mut final_graph).await {
        eprintln!("network persist: graph built but ZSEI persistence failed: {e}");
        save_error.get_or_insert(format!("zsei persist: {e}"));
    }
    NetworkModalityOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error, ..Default::default() }
}

/// POST /zsei/query helper — same contract the other modality pipelines use:
/// envelope `{query, session_token}`, success-gated, returns the inner `result`.
async fn zsei_query(query: serde_json::Value) -> Result<serde_json::Value, String> {
    let host = std::env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());
    let client = reqwest::Client::new();
    let body = serde_json::json!({"query": query, "session_token": ""});
    let resp = client
        .post(format!("{host}/zsei/query")).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default()).header("x-ozone-origin", std::env::var("OZONE_ORIGIN").unwrap_or_default()).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default())
        .json(&body)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("ZSEI unreachable: {e}"))?;
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    if v.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
        Ok(v.get("result").cloned().unwrap_or(serde_json::Value::Null))
    } else {
        Err(v.get("error").and_then(|e| e.as_str()).unwrap_or("zsei query failed").to_string())
    }
}

/// Persist the built graph as a real ModalityGraph container (parent =
/// project) + node/edge payload file — the proven revival pattern.
/// Build + persist the graph of one network configuration dump (2026-12-02). See the action's doc for the row → edge mapping.
/// Traffic counted from the capture's flows (2026-12-03): EVERY address (no top-N cut), ordered by bytes sent + received; per transport protocol, its share of the
/// bytes of all flows. Counts only — nothing is ranked as unusual.
fn traffic_counts(flows: &[pcap::Flow]) -> (Vec<TopTalker>, Vec<ProtocolStat>) {
    use std::collections::BTreeMap;
    let name = |p: u8| match p { 1 => "ICMP".to_string(), 6 => "TCP".to_string(), 17 => "UDP".to_string(), 33 => "DCCP".to_string(), 58 => "ICMPv6".to_string(), 132 => "SCTP".to_string(), n => format!("IP protocol {n}") };
    #[derive(Default)]
    struct Seen { out: u64, inn: u64, packets: u64, flows: u32, destinations: BTreeMap<String, u64>, protocols: BTreeMap<String, u64> }
    let mut hosts: BTreeMap<std::net::IpAddr, Seen> = BTreeMap::new();
    let mut protocols: BTreeMap<String, (u32, u64, u64)> = BTreeMap::new();
    let total: u64 = flows.iter().map(|f| f.bytes).sum();
    for f in flows {
        let protocol = name(f.protocol);
        let row = protocols.entry(protocol.clone()).or_default();
        row.0 += 1;
        row.1 += f.bytes;
        row.2 += f.packets;
        let sender = hosts.entry(f.src).or_default();
        sender.out += f.bytes;
        sender.packets += f.packets;
        sender.flows += 1;
        *sender.destinations.entry(f.dst.to_string()).or_default() += f.bytes;
        *sender.protocols.entry(protocol.clone()).or_default() += f.bytes;
        let receiver = hosts.entry(f.dst).or_default();
        receiver.inn += f.bytes;
        if f.dst != f.src {
            receiver.packets += f.packets;
            receiver.flows += 1;
            *receiver.protocols.entry(protocol).or_default() += f.bytes;
        }
    }
    let by_bytes = |m: BTreeMap<String, u64>| { let mut v: Vec<(String, u64)> = m.into_iter().collect(); v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0))); v.into_iter().map(|(k, _)| k).collect::<Vec<_>>() };
    let mut ordered: Vec<(std::net::IpAddr, Seen)> = hosts.into_iter().collect();
    ordered.sort_by(|a, b| (b.1.out + b.1.inn).cmp(&(a.1.out + a.1.inn)).then_with(|| a.0.cmp(&b.0)));
    let talkers = ordered.into_iter().enumerate().map(|(i, (ip, h))| TopTalker { talker_id: i as u64 + 1, ip_address: ip.to_string(), total_bytes: h.out + h.inn, total_packets: h.packets, total_flows: h.flows, top_destinations: by_bytes(h.destinations), top_protocols: by_bytes(h.protocols), bytes_in: h.inn, bytes_out: h.out }).collect();
    let mut shares: Vec<ProtocolStat> = protocols.into_iter().map(|(protocol, (flow_count, byte_count, packet_count))| ProtocolStat { protocol, flow_count, byte_count, packet_count, fraction_of_total: if total == 0 { 0.0 } else { byte_count as f32 / total as f32 } }).collect();
    shares.sort_by(|a, b| b.byte_count.cmp(&a.byte_count).then_with(|| a.protocol.cmp(&b.protocol)));
    (talkers, shares)
}

fn capture_analysis(executor: &PipelineExecutor, path: &str, idle_timeout_s: u32, layer_depth: u8) -> Result<NetworkAnalysisResult, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let cap = pcap::read(&bytes, idle_timeout_s, layer_depth >= 4).map_err(|e| format!("{path}: {e}"))?;
    let flow_paths: Vec<FlowPath> = cap.flows.iter().enumerate().map(|(i, f)| {
        let protocol = match f.protocol { 6 => TransportProtocol::TCP, 17 => TransportProtocol::UDP, 132 => TransportProtocol::SCTP, 33 => TransportProtocol::DCCP, _ => TransportProtocol::ICMP };
        let flags = [(0x01, TCPFlag::FIN), (0x02, TCPFlag::SYN), (0x04, TCPFlag::RST), (0x08, TCPFlag::PSH), (0x10, TCPFlag::ACK), (0x20, TCPFlag::URG), (0x40, TCPFlag::ECE), (0x80, TCPFlag::CWR)].into_iter().filter(|(bit, _)| f.tcp_flags & bit != 0).map(|(_, flag)| flag).collect();
        FlowPath { flow_id: i as u64 + 1, src_ip: f.src.to_string(), dst_ip: f.dst.to_string(), src_port: f.src_port, dst_port: f.dst_port, protocol, application_protocol: cap.applications.get(&i).map(|a| match *a { "HTTP" => ApplicationProtocol::HTTP, "SSH" => ApplicationProtocol::SSH, "DNS" => ApplicationProtocol::DNS, _ => ApplicationProtocol::HTTPS }), bytes: f.bytes, packets: f.packets, duration_sec: (f.end - f.start) as f32, start_time: f.start, end_time: f.end, hops: Vec::new(), flags, ..Default::default() }
    }).collect();
    let mut seen: std::collections::BTreeMap<std::net::IpAddr, f64> = std::collections::BTreeMap::new();
    for f in &cap.flows { for ip in [f.src, f.dst] { let t = seen.entry(ip).or_insert(f.end); if f.end > *t { *t = f.end; } } }
    // a private / loopback / link-local address is internal by the address plan's definition
    let internal = |ip: &std::net::IpAddr| match ip { std::net::IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local(), std::net::IpAddr::V6(a) => a.is_loopback() || (a.segments()[0] & 0xfe00) == 0xfc00 || (a.segments()[0] & 0xffc0) == 0xfe80 };
    let hosts: Vec<NetworkHost> = seen.iter().enumerate().map(|(i, (ip, last))| NetworkHost { host_id: i as u64 + 1, ip_addresses: vec![ip.to_string()], last_seen: *last, is_internal: internal(ip), ..Default::default() }).collect();
    // a MAC is the host's own only when that MAC was seen with that one IP; a MAC carrying several IPs is a next hop (router), tagged as such
    let mut ips_per_mac: std::collections::BTreeMap<[u8; 6], usize> = Default::default();
    for set in cap.macs.values() { for m in set { *ips_per_mac.entry(*m).or_insert(0) += 1; } }
    let text = |m: &[u8; 6]| m.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(":");
    let mut hosts = hosts;
    for h in hosts.iter_mut() {
        let Some(set) = h.ip_addresses.first().and_then(|a| a.parse::<std::net::IpAddr>().ok()).and_then(|a| cap.macs.get(&a)) else { continue };
        for m in set {
            if set.len() == 1 && ips_per_mac[m] == 1 { h.mac_address = Some(text(m)); } else { h.tags.push(format!("frames-from:{}", text(m))); }
        }
    }
    let mut processing_notes = vec![
        format!("engine: native capture reader; {} IP packets, {} flows (one direction each, idle timeout {} s)", cap.packets, cap.flows.len(), idle_timeout_s),
        "not determined from a capture and left unset: application protocol, encryption, flow direction, anomaly score, hops, host type".to_string(),
    ];
    processing_notes.extend(cap.unused.iter().map(|(why, n)| format!("{n} packets not used: {why}")));
    let (top_talkers, protocol_distribution) = traffic_counts(&cap.flows);
    Ok(NetworkAnalysisResult { top_talkers, protocol_distribution, analysis_id: executor.generate_id(), source_description: format!("capture {path}"), capture_timestamp: cap.first.unwrap_or(0.0), total_host_count: hosts.len() as u32, total_flow_count: flow_paths.len() as u32, capture_duration_sec: (cap.last.unwrap_or(0.0) - cap.first.unwrap_or(0.0)) as f32, total_bytes_captured: cap.bytes, hosts, flow_paths, processing_notes,
        encapsulations: cap.encapsulated.iter().map(|(&(os, od, kind, is, id), &packets)| Encapsulation { kind: kind.to_string(), outer_src: os.to_string(), outer_dst: od.to_string(), inner_src: is.to_string(), inner_dst: id.to_string(), packets }).collect(),
        ..Default::default() })
}

/// The analysis of a file source that has a reader; `None` for the others.
fn file_analysis(executor: &PipelineExecutor, data: &NetworkDataSource) -> Option<Result<NetworkAnalysisResult, String>> {
    let (path, read): (&str, Result<files::Found, String>) = match data {
        NetworkDataSource::NmapXML { file_path } => (file_path, files::nmap(file_path)),
        NetworkDataSource::NetFlowFile { file_path, format: FlowFormat::NetFlow_v5 | FlowFormat::NetFlow_v9 | FlowFormat::IPFIX } => (file_path, files::netflow(file_path)),
        NetworkDataSource::ZeekLogs { log_dir } => (log_dir, files::zeek(log_dir)),
        NetworkDataSource::IPv6Neighbors { file_path } => (file_path, files::ip_neigh(file_path)),
        NetworkDataSource::PcapFile { file_path, .. } => return Some(capture_analysis(executor, file_path, 60, 4)),
        // text table dumps (`show ip bgp`, `bgpdump -m`); binary MRT goes through ReadNetworkConfig format `mrt`
        NetworkDataSource::BGPDump { file_path, format: format @ (BGPFormat::TextDump | BGPFormat::OpenBGPD) } => return Some(routing_analysis(executor, &RoutingDataSource::BGP_Table { file_path: file_path.clone(), format: format.clone() }, true)),
        _ => return None,
    };
    Some(read.map(|found| {
        let internal = |ip: &str| match ip.parse::<std::net::IpAddr>() { Ok(std::net::IpAddr::V4(a)) => a.is_private() || a.is_loopback() || a.is_link_local(), Ok(std::net::IpAddr::V6(a)) => a.is_loopback() || (a.segments()[0] & 0xfe00) == 0xfc00 || (a.segments()[0] & 0xffc0) == 0xfe80, Err(_) => false };
        let mut hosts: Vec<NetworkHost> = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        let mut services = Vec::new();
        let mut add = |hosts: &mut Vec<NetworkHost>, addr: &str| -> usize {
            *index.entry(addr.to_string()).or_insert_with(|| { hosts.push(NetworkHost { host_id: hosts.len() as u64 + 1, ip_addresses: vec![addr.to_string()], is_internal: internal(addr), ..Default::default() }); hosts.len() - 1 })
        };
        for h in &found.hosts {
            let Some(first) = h.addresses.first() else { continue };
            let at = add(&mut hosts, first);
            let entry = &mut hosts[at];
            for a in &h.addresses[1..] { entry.ip_addresses.push(a.clone()); }
            entry.mac_address = h.mac.clone().or(entry.mac_address.take());
            entry.hostname = h.name.clone().or(entry.hostname.take());
            if let Some(s) = &h.status { entry.tags.push(format!("state:{s}")); }
            for p in &h.ports {
                let protocol = match p.protocol.as_str() { "udp" => TransportProtocol::UDP, "sctp" => TransportProtocol::SCTP, "icmp" => TransportProtocol::ICMP, _ => TransportProtocol::TCP };
                let state = match p.state.as_deref() { Some("open") => PortState::Open, Some("closed") => PortState::Closed, Some("filtered") => PortState::Filtered, Some("open|filtered") => PortState::OpenFiltered, Some("closed|filtered") => PortState::ClosedFiltered, Some("unfiltered") => PortState::Unfiltered, _ => PortState::Unknown };   // 2026-12-16: a state the file does not state (or states in a word nmap does not define) is Unknown, never Unfiltered
                entry.open_ports.push(OpenPort { port: p.port, protocol: protocol.clone(), state, service_name: p.service.clone(), service_version: p.version.clone(), banner: p.banner.clone(), ..Default::default() });
                if p.state.as_deref() == Some("open") { if let Some(name) = &p.service { services.push(NetworkService { service_id: services.len() as u64 + 1, host_id: entry.host_id, name: name.clone(), port: p.port, protocol, application_protocol: application_protocol_of_service_name(name).unwrap_or(ApplicationProtocol::Unknown), tls_enabled: service_name_states_tls(name), version: p.version.clone(), ..Default::default() }); } }
            }
        }
        let flow_paths: Vec<FlowPath> = found.flows.iter().enumerate().map(|(i, f)| {
            for a in [&f.src, &f.dst] { add(&mut hosts, a); }
            let protocol = match f.protocol { 17 => TransportProtocol::UDP, 132 => TransportProtocol::SCTP, 1 | 58 => TransportProtocol::ICMP, 33 => TransportProtocol::DCCP, _ => TransportProtocol::TCP };
            FlowPath { flow_id: i as u64 + 1, src_ip: f.src.clone(), dst_ip: f.dst.clone(), src_port: f.src_port, dst_port: f.dst_port, protocol, bytes: f.bytes, packets: f.packets, start_time: f.start, end_time: f.end, duration_sec: (f.end - f.start) as f32, ..Default::default() }
        }).collect();
        NetworkAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("{} {path}", found.kind), total_host_count: hosts.len() as u32, total_flow_count: flow_paths.len() as u32,
            total_bytes_captured: found.flows.iter().map(|f| f.bytes).sum(), hosts, services, flow_paths, processing_notes: found.notes, ..Default::default() }
    }))
}

fn routing_analysis(executor: &PipelineExecutor, data: &RoutingDataSource, include_as_paths: bool) -> Result<NetworkAnalysisResult, String> {
    let read = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("cannot read {p}: {e}"));
    let mut routing_entries: Vec<RoutingEntry> = Vec::new();
    let mut as_paths: Vec<ASPath> = Vec::new();
    let mut processing_notes: Vec<String> = Vec::new();
    let (source, unread) = match data {
        RoutingDataSource::BGP_Table { file_path, .. } => {
            let text = read(file_path)?;
            let unread = if text.lines().find(|l| !l.trim().is_empty()).map_or(false, |l| l.starts_with("TABLE_DUMP") || l.starts_with("BGP4MP")) {
                let (rows, unread) = netconf::bgpdump(&text);
                for r in rows.into_iter().filter(|r| !r.withdrawn_later) {
                    let id = routing_entries.len() as u64 + 1;
                    if include_as_paths {
                        let seq: Vec<u32> = r.as_path.split_whitespace().filter_map(|a| a.parse().ok()).collect();
                        if let Some(&origin) = seq.last() { as_paths.push(ASPath { path_id: id, prefix: r.prefix.clone(), origin_as: origin, as_sequence: seq, next_hop_ip: r.next_hop.clone().unwrap_or_default(), ..Default::default() }); }
                    }
                    routing_entries.push(RoutingEntry { entry_id: id, prefix: r.prefix, next_hop: r.next_hop.unwrap_or_default(), protocol: RoutingProtocol::BGP, ..Default::default() });
                }
                unread
            } else {
                let (rows, unread) = netconf::show_ip_bgp(&text);
                for r in rows {
                    let id = routing_entries.len() as u64 + 1;
                    if include_as_paths {
                        if let Some(&origin) = r.as_path.last() { as_paths.push(ASPath { path_id: id, prefix: r.prefix.clone(), origin_as: origin, as_sequence: r.as_path.clone(), next_hop_ip: r.next_hop.clone(), local_preference: r.local_pref, med: r.med, ..Default::default() }); }
                    }
                    routing_entries.push(RoutingEntry { entry_id: id, prefix: r.prefix, next_hop: r.next_hop, metric: r.med, protocol: RoutingProtocol::BGP, is_best: r.best, ..Default::default() });
                }
                unread
            };
            (format!("BGP table {file_path}"), unread)
        }
        RoutingDataSource::StaticRoutes { file_path } => {
            let (rows, unread) = netconf::ip_route(&read(file_path)?);
            for r in rows { let id = routing_entries.len() as u64 + 1; routing_entries.push(RoutingEntry { entry_id: id, prefix: r.dest, next_hop: r.via.unwrap_or_default(), protocol: RoutingProtocol::Static, ..Default::default() }); }
            (format!("`ip route` output {file_path}"), unread)
        }
        RoutingDataSource::OSPF_LSDB { file_path } => return Err(format!("OSPF database analysis is not implemented ({file_path}): the summary tables state neither masks nor adjacencies")),
        RoutingDataSource::ISIS_LSDB { file_path } => return Err(format!("IS-IS database analysis is not implemented ({file_path})")),
        RoutingDataSource::LookingGlass { endpoint } => return Err(format!("looking-glass queries are not implemented: {endpoint} was not contacted")),
    };
    if routing_entries.is_empty() { return Err(format!("{source}: no route could be read ({} rows unread)", unread.rows.len())); }
    processing_notes.extend(unread.rows.iter().map(|(l, t, why)| format!("line {l} not read ({why}): {t}")));
    Ok(NetworkAnalysisResult { analysis_id: executor.generate_id(), source_description: source, routing_entries, as_paths, processing_notes, ..Default::default() })
}

async fn config_graph(executor: &PipelineExecutor, path: &str, format: &str, project_id: u64, host_name: Option<String>) -> NetworkModalityOutput {
    let fail = |e: String| NetworkModalityOutput { success: false, error: Some(e), ..Default::default() };
    // MRT is binary; every other format is text
    let text = if format == "mrt" { String::new() } else { match std::fs::read_to_string(path) { Ok(t) => t, Err(e) => return fail(format!("cannot read {path}: {e}")) } };
    let graph_id = executor.generate_id();
    let mut nodes: Vec<NetworkGraphNode> = Vec::new();
    let mut edges: Vec<NetworkGraphEdge> = Vec::new();
    let mut ids: HashMap<String, u64> = HashMap::new();
    let mut next_node: u64 = 1;
    let mut next_edge: u64 = 1;
    // one node per distinct (kind, key): the same address / subnet / switch is the same node across rows
    let mut node = |nodes: &mut Vec<NetworkGraphNode>, kind: NetworkNodeType, key: String, content: String| -> u64 {
        let k = format!("{kind:?}:{key}");
        if let Some(&id) = ids.get(&k) { return id; }
        let id = next_node;
        next_node += 1;
        let is_cidr = matches!(kind, NetworkNodeType::SubnetNode);
        let is_ip = matches!(kind, NetworkNodeType::RouterNode);
        nodes.push(NetworkGraphNode {
            node_id: id, node_type: kind, content,
            cidr: is_cidr.then(|| key.clone()), ip_address: is_ip.then(|| key.clone()),
            materialized_path: Some(format!("/Modalities/Network/Project_{}/Graph_{}/Config/{}", project_id, graph_id, id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["network".into(), key.to_lowercase()], hotness_score: 0.0, ..Default::default()
        });
        ids.insert(k, id);
        id
    };
    let mut edge = |edges: &mut Vec<NetworkGraphEdge>, from: u64, to: u64, edge_type: NetworkEdgeType, basis: serde_json::Value| {
        let mut properties = HashMap::new();
        properties.insert("source".to_string(), serde_json::json!(format));
        properties.insert("row".to_string(), basis);
        edges.push(NetworkGraphEdge { edge_id: next_edge, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
        next_edge += 1;
    };
    let host_label = host_name.clone().unwrap_or_else(|| "this host (where the output was taken)".to_string());
    let root = node(&mut nodes, NetworkNodeType::NetworkScene, path.to_string(), format!("Network configuration ({format}) from {path}"));
    let host = node(&mut nodes, NetworkNodeType::HostNode, host_label.clone(), format!("Host {host_label}"));
    edge(&mut edges, root, host, NetworkEdgeType::Contains, serde_json::json!("the machine the dump describes"));
    let unread: netconf::Unread = match format {
        "ip_route" => {
            let (routes, un) = netconf::ip_route(&text);
            for r in routes {
                let subnet = node(&mut nodes, NetworkNodeType::SubnetNode, r.dest.clone(), format!("Destination {}", r.dest));
                edge(&mut edges, root, subnet, NetworkEdgeType::Contains, serde_json::json!({ "line": r.line }));
                if let Some(via) = &r.via {
                    let router = node(&mut nodes, NetworkNodeType::RouterNode, via.clone(), format!("Next hop {via}"));
                    edge(&mut edges, subnet, router, NetworkEdgeType::RoutedThrough, serde_json::json!({ "line": r.line, "dev": r.dev }));
                } else if let Some(src) = &r.src {
                    edge(&mut edges, host, subnet, NetworkEdgeType::InSubnet, serde_json::json!({ "line": r.line, "dev": r.dev, "address": src }));
                }
            }
            un
        }
        "iptables_save" => {
            let (rules, un) = netconf::iptables_save(&text);
            let fw = node(&mut nodes, NetworkNodeType::FirewallNode, host_label.clone(), format!("Firewall of {host_label}"));
            edge(&mut edges, host, fw, NetworkEdgeType::Contains, serde_json::json!("iptables"));
            // NAT_ted_To (2026-12-03): each stated translation, original address → translated address
            let (nats, nat_unread) = netconf::nat_rules(&text);
            for n in nats {
                let from = node(&mut nodes, NetworkNodeType::SubnetNode, n.original.clone(), format!("Endpoint {}", n.original));
                let to = node(&mut nodes, NetworkNodeType::SubnetNode, n.translated.clone(), format!("Endpoint {}", n.translated));
                edge(&mut edges, root, from, NetworkEdgeType::Contains, serde_json::json!({ "line": n.line }));
                edge(&mut edges, root, to, NetworkEdgeType::Contains, serde_json::json!({ "line": n.line }));
                edge(&mut edges, from, to, NetworkEdgeType::NAT_ted_To, serde_json::json!({ "line": n.line, "rule": n.text, "kind": n.kind }));
            }
            let mut un = un;
            un.rows.extend(nat_unread.rows);
            for r in rules {
                let etype = if r.target == "ACCEPT" { NetworkEdgeType::FirewalledBy } else { NetworkEdgeType::BlockedBy };
                let basis = serde_json::json!({ "line": r.line, "rule": r.text, "table": r.table, "chain": r.chain, "protocol": r.protocol, "dport": r.dport, "target": r.target });
                // the endpoint the rule names; a rule naming neither applies to any peer and is recorded on the host itself
                let endpoint = r.source.clone().or_else(|| r.destination.clone());
                let from = match &endpoint {
                    Some(a) => { let n = node(&mut nodes, NetworkNodeType::SubnetNode, a.clone(), format!("Endpoint {a}")); edge(&mut edges, root, n, NetworkEdgeType::Contains, serde_json::json!({ "line": r.line })); n }
                    None => host,
                };
                edge(&mut edges, from, fw, etype, basis);
            }
            un
        }
        "lldp_keyvalue" => {
            let (neighbors, un) = netconf::lldp_keyvalue(&text);
            for n in neighbors {
                let sw = node(&mut nodes, NetworkNodeType::SwitchNode, n.chassis.clone(), format!("Neighbour {}", n.chassis));
                edge(&mut edges, root, sw, NetworkEdgeType::Contains, serde_json::json!("lldp neighbour"));
                edge(&mut edges, host, sw, NetworkEdgeType::ConnectedViaSwitch, serde_json::json!({ "interface": n.interface, "remote_port": n.port }));
            }
            un
        }
        "resolv_conf" => {
            let (servers, un) = netconf::resolv_conf(&text);
            for (line, addr) in servers {
                let dns = node(&mut nodes, NetworkNodeType::HostNode, addr.clone(), format!("DNS server {addr}"));
                edge(&mut edges, root, dns, NetworkEdgeType::Contains, serde_json::json!({ "line": line }));
                edge(&mut edges, host, dns, NetworkEdgeType::ResolvedBy, serde_json::json!({ "line": line }));
            }
            un
        }
        "ip_tunnel" => {
            let (tunnels, un) = netconf::ip_tunnel(&text);
            for t in tunnels {
                let remote = node(&mut nodes, NetworkNodeType::RouterNode, t.remote.clone(), format!("Tunnel endpoint {}", t.remote));
                edge(&mut edges, root, remote, NetworkEdgeType::Contains, serde_json::json!({ "line": t.line }));
                edge(&mut edges, host, remote, NetworkEdgeType::TunneledThrough, serde_json::json!({ "line": t.line, "tunnel": t.name, "mode": t.mode, "local": t.local }));
            }
            un
        }
        "haproxy" => {
            let (rows, un) = netconf::haproxy(&text);
            for r in rows {
                let lb = node(&mut nodes, NetworkNodeType::LoadBalancerNode, r.balancer.clone(), format!("Load balancer {} bind={}", r.balancer, r.binds.join(",")));
                edge(&mut edges, root, lb, NetworkEdgeType::Contains, serde_json::json!({ "section": r.balancer }));
                let server = node(&mut nodes, NetworkNodeType::ServiceNode, r.address.clone(), format!("Server {} at {}", r.server, r.address));
                edge(&mut edges, root, server, NetworkEdgeType::Contains, serde_json::json!({ "line": r.line }));
                edge(&mut edges, server, lb, NetworkEdgeType::LoadBalancedBy, serde_json::json!({ "line": r.line, "backend": r.backend, "algorithm": r.algorithm, "conditional": r.conditional }));
            }
            un
        }
        "bgpdump" => {
            let (adverts, un) = netconf::bgpdump(&text);
            for a in adverts {
                let peer = node(&mut nodes, NetworkNodeType::RouterNode, a.peer.clone(), format!("BGP peer {} AS{}", a.peer, a.peer_as));
                let prefix = node(&mut nodes, NetworkNodeType::SubnetNode, a.prefix.clone(), format!("Prefix {}", a.prefix));
                edge(&mut edges, root, peer, NetworkEdgeType::Contains, serde_json::json!({ "line": a.line }));
                edge(&mut edges, root, prefix, NetworkEdgeType::Contains, serde_json::json!({ "line": a.line }));
                edge(&mut edges, peer, prefix, NetworkEdgeType::AdvertisesPrefix, serde_json::json!({ "line": a.line, "as_path": a.as_path, "next_hop": a.next_hop, "withdrawn_later": a.withdrawn_later }));
            }
            un
        }
        "mrt" => {
            let data = match std::fs::read(path) { Ok(d) => d, Err(e) => return fail(format!("cannot read {path}: {e}")) };
            let (adverts, un) = match mrt::read(&data) { Ok(v) => v, Err(e) => return fail(format!("{path}: {e}")) };
            for a in adverts {
                let peer = node(&mut nodes, NetworkNodeType::RouterNode, a.peer.clone(), format!("BGP peer {} AS{}", a.peer, a.peer_as));
                let prefix = node(&mut nodes, NetworkNodeType::SubnetNode, a.prefix.clone(), format!("Prefix {}", a.prefix));
                edge(&mut edges, root, peer, NetworkEdgeType::Contains, serde_json::json!({ "line": a.line }));
                edge(&mut edges, root, prefix, NetworkEdgeType::Contains, serde_json::json!({ "line": a.line }));
                edge(&mut edges, peer, prefix, NetworkEdgeType::AdvertisesPrefix, serde_json::json!({ "line": a.line, "as_path": a.as_path, "next_hop": a.next_hop, "withdrawn_later": a.withdrawn_later }));
            }
            un
        }
        // MirroredBy (2026-12-03): Cisco SPAN sessions, source port → destination port
        "cisco_monitor" => {
            let (mirrors, un) = netconf::cisco_monitor(&text);
            for m in mirrors {
                let source = node(&mut nodes, NetworkNodeType::SwitchNode, format!("port {}", m.source), format!("Mirrored source {}", m.source));
                let destination = node(&mut nodes, NetworkNodeType::SwitchNode, format!("port {}", m.destination), format!("Mirror destination {}", m.destination));
                edge(&mut edges, root, source, NetworkEdgeType::Contains, serde_json::json!({ "session": m.session }));
                edge(&mut edges, root, destination, NetworkEdgeType::Contains, serde_json::json!({ "session": m.session }));
                edge(&mut edges, source, destination, NetworkEdgeType::MirroredBy, serde_json::json!({ "session": m.session }));
            }
            un
        }
        "cisco_ios" => {
            let (c, un) = netconf::cisco_ios(&text);
            if let Some(h) = &c.hostname { if let Some(n) = nodes.iter_mut().find(|n| n.node_id == host) { n.content = format!("Host {h}"); n.keywords.push(h.to_lowercase()); } }
            for i in &c.interfaces {
                let subnet = node(&mut nodes, NetworkNodeType::SubnetNode, i.network.clone(), format!("Subnet {}", i.network));
                edge(&mut edges, root, subnet, NetworkEdgeType::Contains, serde_json::json!({ "line": i.line }));
                edge(&mut edges, host, subnet, NetworkEdgeType::InSubnet, serde_json::json!({ "line": i.line, "interface": i.name, "address": i.address, "shutdown": i.shutdown }));
            }
            for r in &c.routes {
                let subnet = node(&mut nodes, NetworkNodeType::SubnetNode, r.dest.clone(), format!("Destination {}", r.dest));
                let router = node(&mut nodes, NetworkNodeType::RouterNode, r.via.clone(), format!("Next hop {}", r.via));
                edge(&mut edges, root, subnet, NetworkEdgeType::Contains, serde_json::json!({ "line": r.line }));
                edge(&mut edges, subnet, router, NetworkEdgeType::RoutedThrough, serde_json::json!({ "line": r.line }));
            }
            for p in &c.neighbors {
                let router = node(&mut nodes, NetworkNodeType::RouterNode, p.address.clone(), format!("BGP neighbour {}", p.address));
                edge(&mut edges, root, router, NetworkEdgeType::Contains, serde_json::json!({ "line": p.line }));
                edge(&mut edges, host, router, NetworkEdgeType::BGPPeersWith, serde_json::json!({ "line": p.line, "local_as": p.local_as, "remote_as": p.remote_as }));
            }
            un
        }
        other => return fail(format!("ReadNetworkConfig: unknown format `{other}` (ip_route | iptables_save | lldp_keyvalue | resolv_conf | ip_tunnel | haproxy | bgpdump | mrt | cisco_monitor | cisco_ios)")),
    };
    let unread_rows: Vec<serde_json::Value> = unread.rows.iter().map(|(l, t, why)| serde_json::json!({ "line": l, "text": t, "reason": why })).collect();
    if edges.len() <= 1 { return fail(format!("{path}: no row of format `{format}` could be read ({} unread: {})", unread_rows.len(), serde_json::json!(unread_rows))); }
    let counts = serde_json::json!({ "format": format, "nodes": nodes.len(), "edges": edges.len(), "unread": unread_rows });
    let mut graph = NetworkGraph { graph_id, project_id, source_description: format!("{format} {path}"), nodes, edges, root_node_id: root, state: GraphStateType::default(), created_at: executor.now_iso8601(), updated_at: executor.now_iso8601(), version: 1, ..Default::default() };
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&graph) { save_errors.push(format!("created: {e}")); }
    if let Err(e) = persist_network_graph(&mut graph).await { save_errors.push(format!("persist: {e}")); }
    NetworkModalityOutput { success: true, graph_id: Some(graph.graph_id), graph: Some(graph), query_result: Some(counts), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

/// Several devices' link evidence → one graph: a node per device or hop, a link edge per stated adjacency (ports and source file on the edge), the topology type on the root and in the returned analysis.
async fn read_links(executor: &PipelineExecutor, files: &[LinkFile], project_id: u64) -> NetworkModalityOutput {
    let fail = |e: String| NetworkModalityOutput { success: false, error: Some(e), ..Default::default() };
    let mut all: Vec<(String, links::Link)> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for f in files {
        let text = match std::fs::read_to_string(&f.path) { Ok(t) => t, Err(e) => { notes.push(format!("{}: {e}", f.path)); continue; } };
        match links::read(&text, &f.format, f.device.as_deref()) {
            Ok((ls, n)) => { notes.extend(n.into_iter().map(|x| format!("{}: {x}", f.path))); all.extend(ls.into_iter().map(|l| (f.path.clone(), l))); }
            Err(e) => notes.push(format!("{}: {e}", f.path)),
        }
    }
    if all.is_empty() { return fail(format!("no link was read from {} file(s): {}", files.len(), notes.join("; "))); }
    let only: Vec<links::Link> = all.iter().map(|(_, l)| l.clone()).collect();
    let (kind, basis) = links::classify_reported(&only);
    let topology = kind.and_then(|k| serde_json::from_value::<TopologyType>(serde_json::json!(k)).ok()).unwrap_or(TopologyType::Unknown);
    let mut nodes: Vec<NetworkGraphNode> = vec![NetworkGraphNode { node_id: 1, node_type: NetworkNodeType::NetworkScene, content: format!("Link graph from {} file(s); topology: {} ({basis})", files.len(), kind.unwrap_or("not decided")), version: 1, ..Default::default() }];
    let mut edges: Vec<NetworkGraphEdge> = Vec::new();
    let mut ids: std::collections::BTreeMap<String, u64> = Default::default();
    for (path, l) in &all {
        for name in [&l.a, &l.b] {
            if !ids.contains_key(name) {
                let id = nodes.len() as u64 + 1;
                nodes.push(NetworkGraphNode { node_id: id, node_type: if l.physical { NetworkNodeType::SwitchNode } else { NetworkNodeType::RouterNode }, content: name.clone(), version: 1, ..Default::default() });
                edges.push(NetworkGraphEdge { edge_id: edges.len() as u64 + 1, from_node: 1, to_node: id, edge_type: NetworkEdgeType::Contains, weight: 1.0, version: 1, ..Default::default() });
                ids.insert(name.clone(), id);
            }
        }
        let mut properties = HashMap::new();
        properties.insert("source_file".to_string(), serde_json::json!(path));
        properties.insert("local_port".to_string(), serde_json::json!(l.a_port));
        properties.insert("remote_port".to_string(), serde_json::json!(l.b_port));
        properties.insert("evidence".to_string(), serde_json::json!(if l.physical { "neighbour table" } else { "consecutive traceroute hops" }));
        edges.push(NetworkGraphEdge { edge_id: edges.len() as u64 + 1, from_node: ids[&l.a], to_node: ids[&l.b], edge_type: if l.physical { NetworkEdgeType::ConnectedViaSwitch } else { NetworkEdgeType::RoutedThrough }, weight: 1.0, version: 1, properties, ..Default::default() });
    }
    let mut graph = NetworkGraph { graph_id: executor.generate_id(), project_id, source_description: format!("links from {} file(s)", files.len()), nodes, edges, root_node_id: 1, state: GraphStateType::default(), created_at: executor.now_iso8601(), updated_at: executor.now_iso8601(), version: 1, ..Default::default() };
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&graph) { save_errors.push(format!("created: {e}")); }
    if let Err(e) = persist_network_graph(&mut graph).await { save_errors.push(format!("persist: {e}")); }
    let analysis = NetworkAnalysisResult { topology_type: topology, processing_notes: notes.clone(), ..Default::default() };
    NetworkModalityOutput { success: true, graph_id: Some(graph.graph_id), graph: Some(graph), analysis: Some(analysis), query_result: Some(serde_json::json!({ "topology_type": kind, "basis": basis, "notes": notes })), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

async fn persist_network_graph(graph: &mut NetworkGraph) -> Result<(), String> {
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("network".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("Network graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "NetworkTopology", "created_at": now,
                "updated_at": now, "provenance": "network-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["network"], "relationships": [], "learned_associations": [], "embedding": null},
            "storage": {"db_shard_id": null, "vector_index_ref": null,
                "object_store_path": null, "compression_type": "None"},
            "hints": {"access_frequency": 0, "hotness_score": 0.0, "last_accessed": 0, "centroid": null, "ml_prediction_weight": 0.0},
            "integrity": {"content_hash": [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],
                "semantic_fingerprint": [], "last_verified": 0, "integrity_score": 1.0, "version_history": []},
            "file_context": null, "code_context": null, "text_context": null, "external_ref": null
        }
    });
    let result = zsei_query(serde_json::json!({
        "CreateContainer": { "parent_id": graph.project_id, "container": container }
    })).await?;
    let new_id = result.get("ContainerID").and_then(|c| c.as_u64())
        .ok_or("CreateContainer returned no ContainerID")?;
    let dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
    let rel = format!("graphs/network_{}.json", new_id);
    let abs = std::path::Path::new(&dir).join(&rel);
    if let Some(parent) = abs.parent() { let _ = std::fs::create_dir_all(parent); }
    graph.graph_id = new_id;   // 2026-11-27 (G-EDIT fix): the FULL graph is written under the container id it is returned with, so load_graph / save_graph use this one file
    std::fs::write(&abs, serde_json::to_string_pretty(&*graph).map_err(|e| e.to_string())?).map_err(|e| format!("graph content write failed: {e}"))?;
    let _ = zsei_query(serde_json::json!({
        "UpdateContainer": { "container_id": new_id, "updates": { "storage": {
            "db_shard_id": null, "vector_index_ref": null, "object_store_path": rel,
            "compression_type": "None" }, "metadata": null, "context": null, "hints": null } }
    })).await;
    graph.graph_id = new_id;
    Ok(())
}

// ─────────────────────────────────────────────────────────────────────────────
// HELPER: protocol_str on NetworkService
// ─────────────────────────────────────────────────────────────────────────────

/// 2026-12-16 (READ, not judged): the application protocol a scanner STATES by service name (nmap-services names), through a fixed table of declared protocols. A name not in the table says nothing: None (the protocol stays Unknown and the writers say "not stated").
fn application_protocol_of_service_name(name: &str) -> Option<ApplicationProtocol> {
    let n = name.trim().to_lowercase(); let n = n.strip_prefix("ssl/").unwrap_or(&n).to_string();
    use ApplicationProtocol as A;
    Some(match n.as_str() {
        "http" | "http-alt" | "http-proxy" => if name.trim().to_lowercase().starts_with("ssl/") { A::HTTPS } else { A::HTTP }, "https" | "https-alt" => A::HTTPS,
        "ssh" => A::SSH, "telnet" => A::Telnet, "ftp" => A::FTP, "sftp" => A::SFTP, "ftps" => A::FTPS,
        "smtp" | "submission" => A::SMTP, "imap" => A::IMAP, "pop3" => A::POP3, "lmtp" => A::LMTP,
        "domain" | "dns" => A::DNS, "mdns" => A::MDNS, "llmnr" => A::LLMNR,
        "snmp" => A::SNMP, "syslog" => A::SYSLOG, "ntp" => A::NTP,
        "ldap" => if name.trim().to_lowercase().starts_with("ssl/") { A::LDAPS } else { A::LDAP }, "ldaps" => A::LDAPS, "kerberos-sec" | "kerberos" | "kerberos-master" => A::Kerberos, "radius" => A::RADIUS,
        "ms-wbt-server" | "rdp" => A::RDP, "vnc" => A::VNC, "x11" => A::X11,
        "mysql" => A::MySQL, "postgresql" => A::PostgreSQL, "mongod" | "mongodb" => A::MongoDB, "redis" => A::Redis, "cassandra" => A::Cassandra, "elasticsearch" => A::Elasticsearch,
        "kafka" => A::Kafka, "amqp" => A::AMQP, "mqtt" => A::MQTT,
        "nfs" => A::NFS, "microsoft-ds" | "smb" => A::SMB, "iscsi" => A::iSCSI,
        "bgp" => A::BGP, "openvpn" => A::OpenVPN,
        _ => return None,
    })
}

/// nmap writes `ssl/<service>` (and the name `https`) when it detected a TLS tunnel: that is a stated fact about the port.
fn service_name_states_tls(name: &str) -> bool { let n = name.trim().to_lowercase(); n.starts_with("ssl/") || n == "https" || n == "https-alt" || n == "ldaps" || n == "ftps" }

#[cfg(test)]
mod service_name_read_tests {
    use super::*;
    #[test] fn a_stated_service_name_is_read_as_its_declared_protocol() {
        assert!(matches!(application_protocol_of_service_name("ssh"), Some(ApplicationProtocol::SSH)));
        assert!(matches!(application_protocol_of_service_name("microsoft-ds"), Some(ApplicationProtocol::SMB)));
        assert!(matches!(application_protocol_of_service_name("ssl/http"), Some(ApplicationProtocol::HTTPS)));
        assert!(matches!(application_protocol_of_service_name("http"), Some(ApplicationProtocol::HTTP)));
        assert!(service_name_states_tls("ssl/http") && !service_name_states_tls("http"));
    }
    #[test] fn a_name_outside_the_table_states_nothing() { assert!(application_protocol_of_service_name("tcpwrapped").is_none()); assert!(application_protocol_of_service_name("").is_none()); }
}

impl NetworkService {
    fn protocol_str(&self) -> &str {
        match self.protocol { TransportProtocol::TCP => "tcp", TransportProtocol::UDP => "udp", TransportProtocol::SCTP => "sctp", _ => "?" }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: NetworkModalityAction) -> Result<NetworkModalityOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: NetworkModalityOutput) -> NetworkModalityOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = NetworkAnalysisResult::default();
    let mut any = false;
    if let Some(v) = out.discovered_hosts.as_ref().filter(|v| !v.is_empty()) { a.hosts.extend(v.iter().cloned()); any = true; }
    if let Some(v) = out.flow_paths.as_ref().filter(|v| !v.is_empty()) { a.flow_paths.extend(v.iter().cloned()); any = true; }
    if let Some(v) = &out.resilience_metrics { a.resilience_metrics = Some(v.clone()); any = true; }
    if let Some(v) = out.anomalies.as_ref().filter(|v| !v.is_empty()) { a.anomalies.extend(v.iter().cloned()); any = true; }
    if let Some(v) = out.segments.as_ref().filter(|v| !v.is_empty()) { a.network_segments.extend(v.iter().cloned()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

async fn execute_action(input: NetworkModalityAction) -> Result<NetworkModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        NetworkModalityAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {
            match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
                Ok(outcome) => Ok(NetworkModalityOutput {
                    success: true,
                    link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
                    ..Default::default()
                }),
                Err(e) => Ok(NetworkModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }
        NetworkModalityAction::Analyze { data, discover_hosts, map_services, analyze_flows, detect_anomalies, compute_resilience } => {
            // sources read natively; every record of the file is returned whatever the discover / map flags say
            if let Some(read) = file_analysis(&executor, &data) {
                return Ok(match read {
                    Ok(mut analysis) => {
                        if detect_anomalies || compute_resilience { analysis.processing_notes.push("anomaly detection / resilience were asked for: not run by a file read".to_string()); }
                        NetworkModalityOutput { success: true, analysis: Some(analysis), ..Default::default() }
                    }
                    Err(e) => NetworkModalityOutput { success: false, error: Some(e), ..Default::default() },
                });
            }
            // HONESTY (doctrine audit 2026-11-04, R-FAB / docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md X3): this arm used to return `success: true` with an empty,
            // description-only analysis — a fake success that file_link then turned into a root-only graph. An analysis that did not run FAILS.
            // SALVAGED 2026-11-26: the unreachable body behind this refusal held ONE real piece — this description of the received input — kept and reported in the error;
            // the rest of that body was a fabricated success (invented defaults / an empty analysis) and is not kept (verdict per block: docs/SALVAGE_LEDGER_2026-11-26.md).
            let source_description = match &data {
                NetworkDataSource::NmapXML { file_path } => format!("nmap: {}", file_path),
                NetworkDataSource::PcapFile { file_path, link_type } => format!("pcap: {} link={:?}", file_path, link_type),
                NetworkDataSource::NetFlowFile { file_path, format } => format!("netflow: {} {:?}", file_path, format),
                NetworkDataSource::SNMPWalk { file_path, .. } => format!("snmp: {}", file_path),
                NetworkDataSource::BGPDump { file_path, format } => format!("bgp: {} {:?}", file_path, format),
                NetworkDataSource::CloudTopology { provider, config_path } => format!("cloud: {:?} {}", provider, config_path),
                NetworkDataSource::KubernetesTopology { namespace, .. } => format!("k8s: ns={:?}", namespace),
                NetworkDataSource::LLDPNeighbors { file_path } => format!("lldp: {}", file_path),
                NetworkDataSource::ZeekLogs { log_dir } => format!("zeek: {}", log_dir),
                NetworkDataSource::FirewallRules { file_path, format } => format!("fw: {} {:?}", file_path, format),
                NetworkDataSource::SDNController { endpoint, controller_type } => format!("sdn: {:?} {}", controller_type, endpoint),
                NetworkDataSource::IPv6Neighbors { file_path } => format!("ipv6-nd: {}", file_path),
                NetworkDataSource::LiveCapture { interface, filter } => format!("live: {} filter={:?}", interface, filter),
                NetworkDataSource::MultiSource { sources, .. } => format!("multi: {} sources", sources.len()),
            };
            return Ok(NetworkModalityOutput { success: false, error: Some(format!("{} — received: {}", "network analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a network analysis provider (MCP) to enable it", source_description)), ..Default::default() });
        }

        NetworkModalityAction::CreateGraph { analysis, project_id, judge } => {
            Ok(create_graph(&executor, analysis, project_id, judge).await)
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        NetworkModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        NetworkModalityAction::UpdateGraph { graph_id, updates, project_id } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            let initial_count = graph.nodes.len();

            for update in &updates {
                match update {
                    NetworkUpdate::AddHost { host } => {
                        let primary_ip = host.ip_addresses.first().cloned().unwrap_or_default();
                        graph.nodes.push(NetworkGraphNode {
                            node_id: next_nid, node_type: NetworkNodeType::HostNode,
                            content: format!("Host {}: {} [{}]", not_stated::shown(&host.host_type), primary_ip, host.hostname.as_deref().unwrap_or("?")),
                            ip_address: Some(primary_ip), host_type: (if not_stated::is_stated(&host.host_type) { Some(format!("{:?}",host.host_type)) } else { None }),
                            criticality: (if not_stated::is_stated(&host.criticality) { Some(format!("{:?}",host.criticality)) } else { None }),
                            is_internal: Some(host.is_internal), geo_location: host.geo_location,
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["host".into()], hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(NetworkGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        next_eid += 1; next_nid += 1;
                    }
                    NetworkUpdate::RemoveHost { host_ip } => {
                        let to_remove: Vec<u64> = graph.nodes.iter()
                            .filter(|n| n.ip_address.as_deref() == Some(host_ip.as_str()))
                            .map(|n| n.node_id).collect();
                        for nid in &to_remove {
                            graph.nodes.retain(|n| n.node_id != *nid);
                            graph.edges.retain(|e| e.from_node != *nid && e.to_node != *nid);
                        }
                    }
                    NetworkUpdate::UpdateHostStatus { host_id, new_type, criticality } => {
                        if let Some(n) = graph.nodes.iter_mut().find(|n| {
                            n.node_type == NetworkNodeType::HostNode &&
                            n.content.contains(&host_id.to_string())
                        }) {
                            // an Unknown in the update is "not stated": it does not overwrite what the node already holds
                            if not_stated::is_stated(&new_type) { n.host_type = Some(format!("{:?}", new_type)); }
                            if not_stated::is_stated(&criticality) { n.criticality = Some(format!("{:?}", criticality)); }
                            n.version += 1;
                            n.version_notes.push(VersionNote { version: n.version, note: format!("Status updated: {}/{}", not_stated::shown(&new_type), not_stated::shown(&criticality)), step_index: None, timestamp: now.clone(), change_type: ChangeType::Updated });
                        }
                    }
                    NetworkUpdate::AddService { service } => {
                        graph.nodes.push(NetworkGraphNode {
                            node_id: next_nid, node_type: NetworkNodeType::ServiceNode,
                            content: format!("Service: {} {}/{}:{}", service.name, not_stated::shown(&service.application_protocol), service.protocol_str(), service.port),
                            service_name: Some(service.name.clone()), port: Some(service.port),
                            protocol: Some(format!("{:?}", service.protocol)),
                            health_status: (if not_stated::is_stated(&service.health_status) { Some(format!("{:?}",service.health_status)) } else { None }),
                            is_internal: Some(!service.is_exposed_externally),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["service".into(), service.name.to_lowercase()], hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(NetworkGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        next_eid += 1; next_nid += 1;
                    }
                    NetworkUpdate::RemoveService { service_id } => {
                        graph.nodes.retain(|n| !(matches!(n.node_type, NetworkNodeType::ServiceNode) && n.content.contains(&service_id.to_string())));
                    }
                    NetworkUpdate::AddFlow { flow } => {
                        graph.nodes.push(NetworkGraphNode {
                            node_id: next_nid, node_type: NetworkNodeType::FlowPathNode,
                            content: format!("Flow: {} → {} {:?} bytes={}", flow.src_ip, flow.dst_ip, flow.protocol, flow.bytes),
                            ip_address: Some(flow.src_ip.clone()), port: flow.dst_port,
                            protocol: Some(format!("{:?}", flow.protocol)), bytes: Some(flow.bytes),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["flow".into()], hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(NetworkGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        next_eid += 1; next_nid += 1;
                    }
                    NetworkUpdate::UpdateSecurityZone { zone_id, trust_level } => {
                        if let Some(n) = graph.nodes.iter_mut().find(|n| matches!(n.node_type, NetworkNodeType::SecurityZoneNode) && n.content.contains(&zone_id.to_string())) {
                            n.version += 1;
                            n.version_notes.push(VersionNote { version: n.version, note: format!("Trust level → {:?}", trust_level), step_index: None, timestamp: now.clone(), change_type: ChangeType::Updated });
                        }
                    }
                    NetworkUpdate::AddAnomaly { anomaly } => {
                        graph.nodes.push(NetworkGraphNode {
                            node_id: next_nid, node_type: NetworkNodeType::AnomalyNode,
                            content: format!("Anomaly {:?} [{:?}]: {}", anomaly.anomaly_type, anomaly.severity, anomaly.description),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["anomaly".into()], hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(NetworkGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                        next_eid += 1; next_nid += 1;
                    }
                    NetworkUpdate::UpdateRoutingEntry { entry } => {
                        // Find or create routing entry node
                        let existing = graph.nodes.iter_mut().find(|n| matches!(n.node_type, NetworkNodeType::RoutingEntryNode) && n.cidr.as_deref() == Some(&entry.prefix));
                        if let Some(n) = existing {
                            n.ip_address = Some(entry.next_hop.clone());
                            n.version += 1;
                            n.version_notes.push(VersionNote { version: n.version, note: format!("Routing updated: {} via {}", entry.prefix, entry.next_hop), step_index: None, timestamp: now.clone(), change_type: ChangeType::Updated });
                        } else {
                            graph.nodes.push(NetworkGraphNode {
                                node_id: next_nid, node_type: NetworkNodeType::RoutingEntryNode,
                                content: format!("Route: {} via {} metric={:?} {:?}", entry.prefix, entry.next_hop, entry.metric, entry.protocol),
                                cidr: Some(entry.prefix.clone()), ip_address: Some(entry.next_hop.clone()),
                                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                                keywords: vec!["route".into(), entry.prefix.clone()], hotness_score: 0.0, ..Default::default()
                            });
                            graph.edges.push(NetworkGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid, edge_type: NetworkEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
                            next_eid += 1; next_nid += 1;
                        }
                    }
                }
            }

            graph.version += 1; graph.updated_at = now.clone(); graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote {
                version: graph.version,
                note: format!("{} updates applied, {} new nodes", updates.len(), graph.nodes.len() - initial_count),
                step_index: None, timestamp: now, change_type: ChangeType::Updated,
            });
            executor.save_graph(&graph)?;
            Ok(NetworkModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        NetworkModalityAction::DiscoverNetwork { target, scan_type, port_range, timeout_ms } => {
            // HONESTY (doctrine audit 2026-11-04, R-FAB — docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md): this arm used to return invented numbers/records for network discovery (hosts the arm did not discover were returned). It FAILS instead.
            #[allow(unreachable_code, unused_variables)]
            { return Ok(NetworkModalityOutput { success: false, error: Some("network discovery (hosts the arm did not discover were returned) is not implemented: nothing was computed (the previous output was fabricated: literal metrics / unchanged data presented as a result)".to_string()), ..Default::default() }); }
            // In production: invoke nmap/masscan with constructed arguments, parse output
            // Here we return an empty discovery result with a description
            let cidr = target.cidr.as_deref().unwrap_or("0.0.0.0/0");
            let hosts: Vec<NetworkHost> = target.host_list.iter().enumerate().map(|(i, ip)| NetworkHost {
                host_id: executor.generate_id(),
                ip_addresses: vec![ip.clone()],
                host_type: HostType::Unknown,
                criticality: HostCriticality::Unknown,
                is_internal: true,
                last_seen: executor.generate_id() as f64 / 1e9,
                ..Default::default()
            }).collect();
            Ok(NetworkModalityOutput { success: true, discovered_hosts: Some(hosts), ..Default::default() })
        }

        // 2026-12-03: built — native pcap / pcapng → hosts and one-direction flows. A capture states no hops, applications, encryption or direction: those stay unset.
        NetworkModalityAction::AnalyzeCapture { pcap_path, flow_timeout_sec, layer_depth } => {
            Ok(match capture_analysis(&executor, &pcap_path, flow_timeout_sec, layer_depth) {
                Ok(analysis) => NetworkModalityOutput { success: true, analysis: Some(analysis), ..Default::default() },
                Err(e) => NetworkModalityOutput { success: false, error: Some(e), ..Default::default() },
            })
        }

        // 2026-12-03: built for `show ip bgp`, `bgpdump -m` and `ip route` text; OSPF / IS-IS databases and looking glasses are still refused
        NetworkModalityAction::AnalyzeRoutingTopology { routing_data, include_as_paths } => {
            Ok(match routing_analysis(&executor, &routing_data, include_as_paths) {
                Ok(analysis) => NetworkModalityOutput { success: true, analysis: Some(analysis), ..Default::default() },
                Err(e) => NetworkModalityOutput { success: false, error: Some(e), ..Default::default() },
            })
        }

        NetworkModalityAction::ComputeResilience { graph_id, metrics } => {
            let graph = executor.load_graph(graph_id)?;
            let resilience = PipelineExecutor::compute_resilience_metrics(&graph.nodes, &graph.edges);
            Ok(NetworkModalityOutput { success: true, graph_id: Some(graph_id), resilience_metrics: Some(resilience), ..Default::default() })
        }

        NetworkModalityAction::PathAnalysis { graph_id, source_node_id, target_node_id, path_type, metric, requested_paths, stretch_factor, directed } => {
            // 2026-12-11 (register: an echo). All four `path_type`s answered the same one BFS path: `Shortest`
            // returned the shortest path by hop count, `CriticalPath` returned the SAME path under the word
            // "critical", and `RedundantPaths` returned the SAME path under the word "redundant" — one path, no
            // alternatives computed, no link ever removed, no edge weight read. Now the stored graph is really
            // analysed, the same computation for every `path_type` (the request is named in the output): the
            // shortest path by Dijkstra on a binary heap with the cost the input names — "hops" (1 per link)
            // when it names none, "weight" or "avg_latency_ms" when it does; a link with no usable cost is
            // reported under unusable_links and left out, never given a default; the k shortest loopless
            // paths by Yen's algorithm (k = `requested_paths`, else the method's 3, named in the output;
            // every path found returned with its nodes, links and cost) — except that `AllPaths` with no
            // `requested_paths` enumerates EVERY loopless path until none is left (2026-12-12: more than
            // EVERY_PATH_ENUMERATION_LIMIT is a failure that says so; the old depth-8 search that answered
            // this label is superseded, kept, not removed); redundancy per alternative =
            // link-disjointness and node-disjointness (endpoints excluded) within the stretch factor
            // (`stretch_factor`, else the method's 1.5, named); criticality per best-path link = the exact
            // Dijkstra recompute on the graph without that link, plus its use count over the paths found.
            // An unknown id, an empty graph, an unreachable target, an unknown metric or a bad k / stretch
            // factor is success:false with what was found — never an empty success. The old BFS
            // `find_shortest_path` is superseded (kept, not removed) and no longer called here.
            let graph = executor.load_graph(graph_id)?;
            let path_type_label = format!("{:?}", path_type);
            match PipelineExecutor::path_analysis_core(&graph.nodes, &graph.edges, source_node_id, target_node_id, path_type_label.as_str(), metric.as_deref(), requested_paths, stretch_factor, directed) {
                Ok((result, node_paths)) => Ok(NetworkModalityOutput {
                    success: true,
                    graph_id: Some(graph_id),
                    path_analysis: Some(node_paths),
                    query_result: Some(result),
                    ..Default::default()
                }),
                Err(e) => Ok(NetworkModalityOutput {
                    success: false,
                    graph_id: Some(graph_id),
                    error: Some(format!("PathAnalysis (graph {graph_id}): {e}")),
                    ..Default::default()
                }),
            }
        }

        NetworkModalityAction::DetectAnomalies { graph_id, baseline_graph_id, anomaly_types } => {
            let graph = executor.load_graph(graph_id)?;
            let mut anomalies: Vec<NetworkAnomaly> = Vec::new();
            let now_ts = executor.generate_id() as f64 / 1e9;

            // If baseline provided, compare host counts
            if let Some(baseline_id) = baseline_graph_id {
                if let Ok(baseline) = executor.load_graph(baseline_id) {
                    let current_host_count = graph.nodes.iter().filter(|n| matches!(n.node_type, NetworkNodeType::HostNode)).count();
                    let baseline_host_count = baseline.nodes.iter().filter(|n| matches!(n.node_type, NetworkNodeType::HostNode)).count();
                    if current_host_count > baseline_host_count {
                        anomalies.push(NetworkAnomaly {
                            anomaly_id: executor.generate_id(),
                            anomaly_type: AnomalyType::NewHost,
                            description: format!("{} new hosts detected vs baseline", current_host_count - baseline_host_count),
                            severity: AnomalySeverity::Medium,
                            detected_at: now_ts,
                            evidence: format!("host count: {} → {}", baseline_host_count, current_host_count),
                            ..Default::default()
                        });
                    }
                }
            }

            // Detect hosts with unusual port counts (>50 open ports)
            for node in graph.nodes.iter().filter(|n| matches!(n.node_type, NetworkNodeType::HostNode)) {
                if anomaly_types.contains(&AnomalyType::PortScan) {
                    // Heuristic: high-degree host nodes with many service edges
                    let service_edge_count = graph.edges.iter().filter(|e| e.from_node == node.node_id && matches!(e.edge_type, NetworkEdgeType::ServesOver)).count();
                    if service_edge_count > 50 {
                        anomalies.push(NetworkAnomaly {
                            anomaly_id: executor.generate_id(),
                            anomaly_type: AnomalyType::PortScan,
                            description: format!("Host {} has {} open service edges — possible port scan victim or scanner", node.ip_address.as_deref().unwrap_or("?"), service_edge_count),
                            affected_host_ids: vec![node.node_id],
                            severity: AnomalySeverity::High,
                            detected_at: now_ts,
                            evidence: format!("service_edge_count={}", service_edge_count),
                            ..Default::default()
                        });
                    }
                }
            }

            // Detect high-volume flows
            if anomaly_types.contains(&AnomalyType::BandwidthAnomaly) {
                for node in graph.nodes.iter().filter(|n| matches!(n.node_type, NetworkNodeType::FlowPathNode)) {
                    if let Some(bytes) = node.bytes {
                        if bytes > 10_000_000_000 {  // 10 GB
                            anomalies.push(NetworkAnomaly {
                                anomaly_id: executor.generate_id(),
                                anomaly_type: AnomalyType::BandwidthAnomaly,
                                description: format!("Exceptionally large flow: {:.1} GB from {}", bytes as f64 / 1e9, node.ip_address.as_deref().unwrap_or("?")),
                                severity: AnomalySeverity::High,
                                detected_at: now_ts,
                                evidence: format!("bytes={}", bytes),
                                ..Default::default()
                            });
                        }
                    }
                }
            }

            Ok(NetworkModalityOutput { success: true, graph_id: Some(graph_id), anomalies: Some(anomalies), ..Default::default() })
        }

        NetworkModalityAction::ReadLinks { files, project_id } => Ok(read_links(&executor, &files, project_id).await),

        NetworkModalityAction::SegmentNetwork { graph_id, method, judge } => {
            let graph = executor.load_graph(graph_id)?;
            // one segment per stated VLAN / zone / subnet node; its members are what the graph links to it
            // each segment comes with its member device ids: the evidence its type is judged on
            let segments_of = |wanted: fn(&NetworkNodeType) -> bool| -> Vec<(NetworkSegment, Vec<u64>)> {
                graph.nodes.iter().filter(|n| wanted(&n.node_type)).map(|n| {
                    let mut s = segment_from_edges(&graph.nodes, &graph.edges, n.node_id);
                    s.segment_id = executor.generate_id();
                    s.name = n.cidr.clone().unwrap_or_else(|| n.content.clone());
                    (s, segment_member_ids(&graph.nodes, &graph.edges, n.node_id))
                }).collect()
            };

            let segment_pairs: Vec<(NetworkSegment, Vec<u64>)> = match method {
                SegmentationMethod::VLAN => segments_of(|t| matches!(t, NetworkNodeType::VLANNode)),
                SegmentationMethod::SecurityZone => segments_of(|t| matches!(t, NetworkNodeType::SecurityZoneNode)),
                SegmentationMethod::Subnet => segments_of(|t| matches!(t, NetworkNodeType::SubnetNode)),
                SegmentationMethod::Community_Detection => {
                    // Simplified community detection: connected components via BFS
                    let valid_ids: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut adj: HashMap<u64, Vec<u64>> = HashMap::new();
                    for e in &graph.edges {
                        adj.entry(e.from_node).or_default().push(e.to_node);
                        adj.entry(e.to_node).or_default().push(e.from_node);
                    }
                    let mut visited: std::collections::HashSet<u64> = std::collections::HashSet::new();
                    let mut community_idx = 0u32;
                    let mut segments: Vec<(NetworkSegment, Vec<u64>)> = Vec::new();
                    for &nid in &valid_ids {
                        if visited.contains(&nid) { continue; }
                        let mut component: Vec<u64> = Vec::new();
                        let mut queue = std::collections::VecDeque::new();
                        queue.push_back(nid);
                        visited.insert(nid);
                        while let Some(cur) = queue.pop_front() {
                            component.push(cur);
                            if let Some(nbrs) = adj.get(&cur) {
                                for &nbr in nbrs {
                                    if !visited.contains(&nbr) { visited.insert(nbr); queue.push_back(nbr); }
                                }
                            }
                        }
                        if component.len() > 1 {
                            community_idx += 1;
                            segments.push((NetworkSegment {
                                segment_id: executor.generate_id(),
                                name: format!("Community-{}", community_idx),
                                segment_type: SegmentType::Unknown,
                                host_count: component.len() as u32,
                                service_count: 0,
                                boundary_devices: vec![],
                                is_isolated: false,
                            }, component.clone()));
                        }
                    }
                    segments
                }
                _ => return Ok(NetworkModalityOutput { success: false, error: Some(format!("segmentation by {method:?} is not computed: no segments are made up for it")), ..Default::default() }),
            };

            // 2026-12-16: the segment TYPE is a judgement (rule nominates, judge decides): a declared type is picked on the member composition and voted (site network:segment_type).
            // No judging, no pick, or a NO leaves it Unknown (a row goes to the review store). The evidence is the stated host types counted (every member counted, none cut) and the device kinds.
            let mut segments: Vec<NetworkSegment> = Vec::new();
            for (mut seg, members) in segment_pairs {
                if judge && !members.is_empty() {
                    let mut by_type: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
                    for m in &members {
                        if let Some(n) = graph.nodes.iter().find(|n| n.node_id == *m) {
                            let label = n.host_type.clone().filter(|h| !not_stated::is_unknown_label(h)).unwrap_or_else(|| format!("{:?} (host type not stated)", n.node_type));
                            *by_type.entry(label).or_insert(0) += 1;
                        }
                    }
                    let evidence = format!("network segment named {:?}; {} member device(s); member composition (stated host type: count): {:?}; services reached: {}; boundary devices: {}; isolated: {}", seg.name, members.len(), by_type, seg.service_count, seg.boundary_devices.len(), seg.is_isolated);
                    let variants = ["Corporate", "Guest", "IoT", "OT", "DMZ", "Management", "Cloud"];
                    let ex = &executor;
                    if let Some(name) = crate::judge::pick_declared("network:segment_type", &evidence, &variants, |p: String| async move { ex.llm_zero_shot(&p, 20).await }).await {
                        if let Ok(st) = serde_json::from_value::<SegmentType>(serde_json::json!(name)) { seg.segment_type = st; }
                    }
                }
                segments.push(seg);
            }
            Ok(NetworkModalityOutput { success: true, graph_id: Some(graph_id), segments: Some(segments), ..Default::default() })
        }

        NetworkModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                NetworkGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming": incoming, "outgoing": outgoing })
                }
                NetworkGraphQuery::HostsByType { host_type } => {
                    let hosts: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, NetworkNodeType::HostNode) &&
                            n.host_type.as_deref().map(|t| t.to_lowercase().contains(&host_type.to_lowercase())).unwrap_or(false))
                        .collect();
                    serde_json::json!({ "hosts": hosts, "count": hosts.len() })
                }
                NetworkGraphQuery::ServicesByProtocol { protocol } => {
                    let svcs: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, NetworkNodeType::ServiceNode) &&
                            n.protocol.as_deref().map(|p| p.to_lowercase().contains(&protocol.to_lowercase())).unwrap_or(false))
                        .collect();
                    serde_json::json!({ "services": svcs, "count": svcs.len() })
                }
                NetworkGraphQuery::HostsInSubnet { cidr } => {
                    // Find subnet node, then hosts connected via InSubnet
                    let sn_nid = graph.nodes.iter()
                        .find(|n| matches!(n.node_type, NetworkNodeType::SubnetNode) && n.cidr.as_deref() == Some(&cidr))
                        .map(|n| n.node_id);
                    let hosts: Vec<_> = if let Some(sn_id) = sn_nid {
                        let host_nids: std::collections::HashSet<u64> = graph.edges.iter()
                            .filter(|e| e.to_node == sn_id && matches!(e.edge_type, NetworkEdgeType::InSubnet))
                            .map(|e| e.from_node)
                            .collect();
                        graph.nodes.iter().filter(|n| host_nids.contains(&n.node_id)).collect()
                    } else { vec![] };
                    serde_json::json!({ "hosts": hosts, "subnet": cidr })
                }
                NetworkGraphQuery::HostsInSecurityZone { zone_id } => {
                    let zone_nid = graph.nodes.iter()
                        .find(|n| matches!(n.node_type, NetworkNodeType::SecurityZoneNode) && n.content.contains(&zone_id.to_string()))
                        .map(|n| n.node_id);
                    let hosts: Vec<_> = if let Some(znid) = zone_nid {
                        // Find subnets in zone, then hosts in subnets
                        let subnet_nids: std::collections::HashSet<u64> = graph.edges.iter()
                            .filter(|e| e.to_node == znid && matches!(e.edge_type, NetworkEdgeType::InSecurityZone))
                            .map(|e| e.from_node)
                            .collect();
                        let host_nids: std::collections::HashSet<u64> = graph.edges.iter()
                            .filter(|e| subnet_nids.contains(&e.to_node) && matches!(e.edge_type, NetworkEdgeType::InSubnet))
                            .map(|e| e.from_node)
                            .collect();
                        graph.nodes.iter().filter(|n| host_nids.contains(&n.node_id)).collect()
                    } else { vec![] };
                    serde_json::json!({ "hosts": hosts })
                }
                NetworkGraphQuery::FlowsBetween { src_ip, dst_ip } => {
                    let flows: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, NetworkNodeType::FlowPathNode) &&
                            n.ip_address.as_deref() == Some(src_ip.as_str()) &&
                            n.content.contains(&dst_ip))
                        .collect();
                    serde_json::json!({ "flows": flows })
                }
                NetworkGraphQuery::AnomaliesBySeverity { min_severity } => {
                    let target_sevs: Vec<&str> = match min_severity.as_str() {
                        "Critical" => vec!["Critical"],
                        "High" => vec!["High", "Critical"],
                        "Medium" => vec!["Medium", "High", "Critical"],
                        _ => vec!["Info", "Low", "Medium", "High", "Critical"],
                    };
                    let anomalies: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, NetworkNodeType::AnomalyNode) &&
                            target_sevs.iter().any(|&s| n.content.contains(s)))
                        .collect();
                    serde_json::json!({ "anomalies": anomalies, "count": anomalies.len() })
                }
                NetworkGraphQuery::BGPPeers => {
                    let peers: Vec<_> = graph.nodes.iter()
                        .filter(|n| n.content.contains("BGP Peer"))
                        .collect();
                    serde_json::json!({ "bgp_peers": peers })
                }
                NetworkGraphQuery::CriticalHosts => {
                    let critical: Vec<_> = graph.nodes.iter()
                        .filter(|n| matches!(n.node_type, NetworkNodeType::HostNode) &&
                            n.criticality.as_deref().map(|c| c == "Critical" || c == "High").unwrap_or(false))
                        .collect();
                    serde_json::json!({ "critical_hosts": critical, "count": critical.len() })
                }
                NetworkGraphQuery::ServiceDependencies { service_id } => {
                    // Find all DependsOnService edges from this service node
                    let deps: Vec<_> = graph.edges.iter()
                        .filter(|e| e.from_node == service_id && matches!(e.edge_type, NetworkEdgeType::DependsOnService))
                        .collect();
                    let dep_nodes: Vec<_> = deps.iter()
                        .filter_map(|e| graph.nodes.iter().find(|n| n.node_id == e.to_node))
                        .collect();
                    serde_json::json!({ "dependencies": dep_nodes, "edges": deps })
                }
                NetworkGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter()
                        .filter(|e| (e.from_node == node_id || e.to_node == node_id) &&
                            matches!(e.edge_type,
                                NetworkEdgeType::PlacedIn3D |
                                NetworkEdgeType::GeoReferenced |
                                NetworkEdgeType::CarriedByEM |
                                NetworkEdgeType::ImplementedByCode |
                                NetworkEdgeType::ControlPlaneOf
                            ))
                        .collect();
                    serde_json::json!({ "cross_modal_links": links })
                }
                NetworkGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                NetworkGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                NetworkGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
            };
            Ok(NetworkModalityOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        NetworkModalityAction::ReadEdgeList { path } => {
            let mut r = edgelist::read_edge_list(&path)?;
            // the graph's own measures, from the native metrics (undirected simple graph; node_id = index in `nodes`)
            let nodes: Vec<NetworkGraphNode> = (0..r["nodes"].as_array().map(Vec::len).unwrap_or(0) as u64).map(|i| NetworkGraphNode { node_id: i, ..Default::default() }).collect();
            let edges: Vec<NetworkGraphEdge> = r["edges"].as_array().into_iter().flatten().filter_map(|e| Some(NetworkGraphEdge { from_node: e["a"].as_u64()?, to_node: e["b"].as_u64()?, ..Default::default() })).collect();
            r["metrics"] = serde_json::to_value(PipelineExecutor::compute_resilience_metrics(&nodes, &edges)).map_err(|e| e.to_string())?;
            Ok(NetworkModalityOutput { success: true, query_result: Some(r), ..Default::default() })
        }

        NetworkModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(NetworkModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        NetworkModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                NetworkSemanticHook::OnGraphCreated | NetworkSemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_semantic_relationships_validated(&graph.nodes).await;
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    let mut added = 0;
                    for (from, to, etype, reason) in new_edges {
                        if valid.contains(&from) && valid.contains(&to) && from != to && !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) {
                            graph.edges.push(NetworkGraphEdge {
                                edge_id: next_eid, from_node: from, to_node: to,
                                edge_type: etype, weight: 1.0,
                                provenance: EdgeProvenance::DerivedFromHook, version: 1,
                                properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p },
                                ..Default::default()
                            });
                            next_eid += 1; added += 1;
                        }
                    }
                    graph.version_notes.push(VersionNote { version: graph.version + 1, note: format!("Inferred {} new semantic edges", added), step_index: None, timestamp: now.clone(), change_type: ChangeType::EnrichedBySemantic });
                    graph.version += 1;
                    graph.state = GraphStateType::SemanticEnriched;
                }
                NetworkSemanticHook::OnEdgeCompletion => {
                    // Remove dangling edges
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let before = graph.edges.len();
                    graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                    let removed = before - graph.edges.len();
                    if removed > 0 {
                        graph.version_notes.push(VersionNote { version: graph.version + 1, note: format!("Cleaned {} dangling edges", removed), step_index: None, timestamp: now.clone(), change_type: ChangeType::Updated });
                        graph.version += 1;
                    }
                }
                NetworkSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(NetworkModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    graph.state = GraphStateType::CrossLinked;
                    graph.version += 1;
                    graph.version_notes.push(VersionNote {
                        version: graph.version,
                        note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id),
                        step_index: None, timestamp: now.clone(), change_type: ChangeType::CrossLinked,
                    });
                    // Add cross-modal ref node
                    let ref_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
                    let next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    graph.nodes.push(NetworkGraphNode {
                        node_id: ref_nid, node_type: NetworkNodeType::CrossModalRef,
                        content: format!("CrossModal→{} graph={}", target_modality, target_graph_id),
                        materialized_path: Some(format!("/Modalities/NetworkTopology/Project_{}/Graph_{}/CrossModal/{}", graph.project_id, graph_id, target_graph_id)),
                        provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                        keywords: vec!["cross-modal".into(), target_modality.clone()], hotness_score: 0.0, ..Default::default()
                    });
                    let etype = match target_modality.as_str() {
                        "3d"         => NetworkEdgeType::PlacedIn3D,
                        "geospatial" => NetworkEdgeType::GeoReferenced,
                        "em" | "electromagnetic" => NetworkEdgeType::CarriedByEM,
                        "code"       => NetworkEdgeType::ImplementedByCode,
                        "control"    => NetworkEdgeType::ControlPlaneOf,
                        _            => NetworkEdgeType::Contains,
                    };
                    graph.edges.push(NetworkGraphEdge { edge_id: next_eid, from_node: graph.root_node_id, to_node: ref_nid, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_graph_id".into(), serde_json::json!(target_graph_id)); p }, ..Default::default() });
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(NetworkModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        NetworkModalityAction::ExportProduct { graph_id, format } => {
            // SALVAGED 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): the export body that sat unreachable behind the honest early return was REAL serialization (CSV edge list,
            // DOT, D3 JSON, Cytoscape JSON). It was disabled for two faults, now fixed instead of discarded: (1) write errors were ignored and `success: true` was returned
            // anyway → a failed write is now an error; (2) formats it did not implement got the graph's JSON under a .graphml/.gexf/... name → GraphML, GEXF and GeoJSON
            // are written for real; Nmap XML / NetFlow CSV are CAPTURE formats (writing them from a graph would invent scan or flow records) and Custom have no writer →
            // refused by name. Labels are the FULL node content (the old 30-character label cut is removed). Every node and edge is written.
            let graph = executor.load_graph(graph_id)?;
            let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
            let (ext, body): (&str, String) = match &format {
                NetworkExportFormat::CSV_Edgelist => {
                    let mut csv = String::from("from_node_id,to_node_id,edge_type,weight\n");
                    for e in &graph.edges { csv.push_str(&format!("{},{},{:?},{}\n", e.from_node, e.to_node, e.edge_type, e.weight)); }
                    ("csv", csv)
                }
                NetworkExportFormat::DOT => {
                    let mut dot = format!("digraph network_{} {{\n  graph [layout=neato];\n", graph_id);
                    for n in &graph.nodes { dot.push_str(&format!("  {} [label=\"{}\"];\n", n.node_id, n.content.replace('\\', "\\\\").replace('"', "\\\""))); }
                    for e in &graph.edges { dot.push_str(&format!("  {} -> {} [label=\"{:?}\"];\n", e.from_node, e.to_node, e.edge_type)); }
                    dot.push_str("}\n"); ("dot", dot)
                }
                NetworkExportFormat::D3_JSON => ("json", serde_json::to_string_pretty(&serde_json::json!({
                    "nodes": graph.nodes.iter().map(|n| serde_json::json!({ "id": n.node_id, "label": n.content, "type": format!("{:?}", n.node_type), "group": format!("{:?}", n.node_type),
                        "ip": n.ip_address, "criticality": n.criticality, "hotness": n.hotness_score })).collect::<Vec<_>>(),
                    "links": graph.edges.iter().map(|e| serde_json::json!({ "source": e.from_node, "target": e.to_node, "type": format!("{:?}", e.edge_type), "weight": e.weight })).collect::<Vec<_>>(),
                })).map_err(|e| e.to_string())?),
                NetworkExportFormat::Cytoscape_JSON => ("json", serde_json::to_string_pretty(&serde_json::json!({ "elements": {
                    "nodes": graph.nodes.iter().map(|n| serde_json::json!({ "data": { "id": n.node_id.to_string(), "label": n.content, "type": format!("{:?}", n.node_type) } })).collect::<Vec<_>>(),
                    "edges": graph.edges.iter().map(|e| serde_json::json!({ "data": { "id": e.edge_id.to_string(), "source": e.from_node.to_string(), "target": e.to_node.to_string(), "type": format!("{:?}", e.edge_type) } })).collect::<Vec<_>>(),
                } })).map_err(|e| e.to_string())?),
                NetworkExportFormat::GraphML => {
                    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\">\n  <key id=\"label\" for=\"node\" attr.name=\"label\" attr.type=\"string\"/>\n  <key id=\"ntype\" for=\"node\" attr.name=\"type\" attr.type=\"string\"/>\n  <key id=\"ip\" for=\"node\" attr.name=\"ip\" attr.type=\"string\"/>\n  <key id=\"etype\" for=\"edge\" attr.name=\"type\" attr.type=\"string\"/>\n  <key id=\"weight\" for=\"edge\" attr.name=\"weight\" attr.type=\"double\"/>\n");
                    x.push_str(&format!("  <graph id=\"network_{}\" edgedefault=\"directed\">\n", graph_id));
                    for n in &graph.nodes { x.push_str(&format!("    <node id=\"n{}\"><data key=\"label\">{}</data><data key=\"ntype\">{:?}</data>{}</node>\n", n.node_id, esc(&n.content), n.node_type, n.ip_address.as_deref().map(|ip| format!("<data key=\"ip\">{}</data>", esc(ip))).unwrap_or_default())); }
                    for e in &graph.edges { x.push_str(&format!("    <edge id=\"e{}\" source=\"n{}\" target=\"n{}\"><data key=\"etype\">{:?}</data><data key=\"weight\">{}</data></edge>\n", e.edge_id, e.from_node, e.to_node, e.edge_type, e.weight)); }
                    x.push_str("  </graph>\n</graphml>\n"); ("graphml", x)
                }
                NetworkExportFormat::GEXF => {
                    let mut x = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gexf xmlns=\"http://gexf.net/1.3\" version=\"1.3\">\n  <graph mode=\"static\" defaultedgetype=\"directed\">\n    <nodes>\n");
                    for n in &graph.nodes { x.push_str(&format!("      <node id=\"{}\" label=\"{}\"/>\n", n.node_id, esc(&n.content))); }
                    x.push_str("    </nodes>\n    <edges>\n");
                    for e in &graph.edges { x.push_str(&format!("      <edge id=\"{}\" source=\"{}\" target=\"{}\" weight=\"{}\" label=\"{:?}\"/>\n", e.edge_id, e.from_node, e.to_node, e.weight, e.edge_type)); }
                    x.push_str("    </edges>\n  </graph>\n</gexf>\n"); ("gexf", x)
                }
                NetworkExportFormat::GeoJSON => {
                    // nodes WITH a measured geo_location ([lat, lon] as stored → GeoJSON [lon, lat]) become Points; an edge whose two ends both have one becomes a LineString;
                    // everything else is counted in the collection's properties (never placed at an invented position)
                    let pos: std::collections::HashMap<u64, [f64; 2]> = graph.nodes.iter().filter_map(|n| n.geo_location.map(|g| (n.node_id, [g[1], g[0]]))).collect();
                    let mut feats: Vec<serde_json::Value> = graph.nodes.iter().filter_map(|n| pos.get(&n.node_id).map(|p| serde_json::json!({"type": "Feature", "geometry": {"type": "Point", "coordinates": p}, "properties": {"node_id": n.node_id, "label": n.content, "type": format!("{:?}", n.node_type), "ip": n.ip_address}}))).collect();
                    feats.extend(graph.edges.iter().filter_map(|e| Some(serde_json::json!({"type": "Feature", "geometry": {"type": "LineString", "coordinates": [pos.get(&e.from_node)?, pos.get(&e.to_node)?]}, "properties": {"edge_id": e.edge_id, "type": format!("{:?}", e.edge_type), "weight": e.weight}}))));
                    ("geojson", serde_json::to_string_pretty(&serde_json::json!({"type": "FeatureCollection", "features": feats, "properties": {"nodes_without_location": graph.nodes.len() - pos.len(), "coordinate_order_note": "stored geo_location [lat, lon] written as GeoJSON [lon, lat]"}})).map_err(|e| e.to_string())?)
                }
                NetworkExportFormat::Nmap_XML | NetworkExportFormat::NetFlow_CSV => return Ok(NetworkModalityOutput { success: false, error: Some(format!("{:?} is a CAPTURE format: writing it from a graph would invent scan / flow records — use GraphML, GEXF, DOT, CSV_Edgelist, D3_JSON, Cytoscape_JSON or GeoJSON", format)), ..Default::default() }),
                NetworkExportFormat::Custom(s) => return Ok(NetworkModalityOutput { success: false, error: Some(format!("no writer for custom format '{s}'")), ..Default::default() }),
            };
            let export_path = std::env::temp_dir().join(format!("net_export_{}.{}", graph_id, ext)).to_string_lossy().to_string();
            match std::fs::write(&export_path, body) {
                Ok(()) => Ok(NetworkModalityOutput { success: true, graph_id: Some(graph_id), export_path: Some(export_path), ..Default::default() }),
                Err(e) => Ok(NetworkModalityOutput { success: false, error: Some(format!("export write failed at {export_path}: {e}")), ..Default::default() }),
            }
        }

        NetworkModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("network_topology", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(NetworkModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(NetworkModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        NetworkModalityAction::ReadNetworkConfig { path, format, project_id, host_name } => Ok(config_graph(&executor, &path, &format, project_id, host_name).await),

        NetworkModalityAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();

            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success

            for op in operations {
                match op {
                    NetworkOperation::RefreshHostInventory => { not_done.push("RefreshHostInventory: not done — the stored graph holds RESULTS, not the source data / model this needs; run Analyze with the capture / inventory source (the previous body only wrote a version note claiming the work)".to_string()); }
                    NetworkOperation::RecomputePaths => { not_done.push("RecomputePaths: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    NetworkOperation::CrossLinkToGeo { geo_graph_id } => { let _ = (&geo_graph_id,); not_done.push("CrossLinkToGeo: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    NetworkOperation::CrossLinkToEM { em_graph_id } => { let _ = (&em_graph_id,); not_done.push("CrossLinkToEM: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    NetworkOperation::CrossLinkTo3D { three_d_graph_id } => { let _ = (&three_d_graph_id,); not_done.push("CrossLinkTo3D: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                    NetworkOperation::DetectSegmentation => { not_done.push("DetectSegmentation: not done — the stored graph holds RESULTS, not the source data / model this needs; run the topology analysis (the previous body only wrote a version note claiming the work)".to_string()); }
                    NetworkOperation::ComputeResilienceMetrics => {
                        let metrics = PipelineExecutor::compute_resilience_metrics(&graph.nodes, &graph.edges);
                        // Store metrics as properties on root node
                        if let Some(root) = graph.nodes.iter_mut().find(|n| matches!(n.node_type, NetworkNodeType::NetworkScene)) {
                            root.version += 1;
                            root.version_notes.push(VersionNote {
                                version: root.version,
                                note: format!("Resilience: node_conn={} edge_conn={} diam={} spof={}",
                                    metrics.node_connectivity, metrics.edge_connectivity,
                                    metrics.diameter, metrics.single_points_of_failure.len()),
                                step_index: None, timestamp: now.clone(), change_type: ChangeType::EnrichedBySemantic,
                            });
                        }
                        graph.version += 1;
                        graph.version_notes.push(VersionNote { version: graph.version, note: "Resilience metrics computed".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::EnrichedBySemantic });
                    }
                    NetworkOperation::ExportTopologyFile => { not_done.push("ExportTopologyFile: not done — the stored graph holds RESULTS, not the source data / model this needs; run the network export action (real writers) (the previous body only wrote a version note claiming the work)".to_string()); }
                }   // 2026-11-27 (build pass): the closing brace of `match op` was lost in the 2026-11-26 not_done edit
            }

            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(NetworkModalityOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) }, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// PartialEq for enums used in comparisons above
// ─────────────────────────────────────────────────────────────────────────────

impl PartialEq for TrustLevel {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

impl PartialEq for K8sServiceType {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

impl PartialEq for BGPSessionState {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

impl PartialEq for NetworkNodeType {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN
// ─────────────────────────────────────────────────────────────────────────────

/// Hosts linked to a segment node (either direction), the services linked to those hosts, the routers / firewalls among the members that
/// also connect to something outside, and whether anything leaves at all. The type is not stated by a VLAN, zone or subnet node: Unknown.
/// The device ids linked to a segment node (the same members `segment_from_edges` counts).
fn segment_member_ids(nodes: &[NetworkGraphNode], edges: &[NetworkGraphEdge], segment: u64) -> Vec<u64> {
    let kind = |id: u64| nodes.iter().find(|n| n.node_id == id).map(|n| &n.node_type);
    let linked = |id: u64| edges.iter().filter_map(move |e| if e.from_node == id { Some(e.to_node) } else if e.to_node == id { Some(e.from_node) } else { None });
    let device = |id: u64| matches!(kind(id), Some(NetworkNodeType::HostNode | NetworkNodeType::RouterNode | NetworkNodeType::SwitchNode | NetworkNodeType::FirewallNode | NetworkNodeType::LoadBalancerNode | NetworkNodeType::WirelessAPNode));
    linked(segment).filter(|&id| device(id)).collect::<std::collections::BTreeSet<u64>>().into_iter().collect()
}

fn segment_from_edges(nodes: &[NetworkGraphNode], edges: &[NetworkGraphEdge], segment: u64) -> NetworkSegment {
    let kind = |id: u64| nodes.iter().find(|n| n.node_id == id).map(|n| &n.node_type);
    let linked = |id: u64| edges.iter().filter_map(move |e| if e.from_node == id { Some(e.to_node) } else if e.to_node == id { Some(e.from_node) } else { None });
    let device = |id: u64| matches!(kind(id), Some(NetworkNodeType::HostNode | NetworkNodeType::RouterNode | NetworkNodeType::SwitchNode | NetworkNodeType::FirewallNode | NetworkNodeType::LoadBalancerNode | NetworkNodeType::WirelessAPNode));
    let members: std::collections::BTreeSet<u64> = linked(segment).filter(|&id| device(id)).collect();
    let services: std::collections::BTreeSet<u64> = members.iter().flat_map(|&m| linked(m)).filter(|&id| matches!(kind(id), Some(NetworkNodeType::ServiceNode))).collect();
    let leaves = |m: u64| linked(m).any(|o| device(o) && !members.contains(&o));
    NetworkSegment {
        segment_id: 0,
        name: String::new(),
        segment_type: SegmentType::Unknown,
        host_count: members.iter().filter(|&&m| matches!(kind(m), Some(NetworkNodeType::HostNode))).count() as u32,
        service_count: services.len() as u32,
        boundary_devices: members.iter().copied().filter(|&m| matches!(kind(m), Some(NetworkNodeType::RouterNode | NetworkNodeType::FirewallNode)) && leaves(m)).collect(),
        is_isolated: !members.is_empty() && !members.iter().any(|&m| leaves(m)),
    }
}

fn main() {
    // graph-first editing, shared by every modality (shared/source_graph.rs)
    if source_graph::intercept_judged("network", source_graph::record_starts, judge::confirm_blocking) {
        return;
    }
    let args: Vec<String> = std::env::args().collect();
    let mut input_json = String::new();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--input" && i + 1 < args.len() {
            input_json = ozone_input_arg(&args[i + 1]);
            i += 2;
        } else {
            i += 1;
        }
    }
    // 2026-11-26 (EDITED; compiles 2026-12-14): no --input → read the action from STDIN (graph-mcp autotool / extractors call this way; the old path exited with a usage line)
    if input_json.is_empty() { use std::io::Read; let _ = std::io::stdin().read_to_string(&mut input_json); }
    if input_json.is_empty() {
        eprintln!("Usage: network_topology --input '<json>'");
        std::process::exit(1);
    }
    graph_enrich::remember_input(&input_json); // 2026-12-18: the creation's own input is kept for the judged pass of its graph
    // CONTRACT UNIFICATION (2026-10-14): the host serializes the
    // PipelineInput envelope {"data": {...}, "context": {...}} — unwrap
    // `data` when present (the text/math contract), else parse the payload
    // as-is. Every pipeline now speaks ONE dispatch contract.
    let input_json = {
        let probe: serde_json::Value = match serde_json::from_str(&input_json) {
            Ok(v) => v,
            Err(_) => serde_json::Value::Null,
        };
        match probe.get("data") {
            Some(inner) if probe.get("context").is_some() => inner.to_string(),
            _ => input_json,
        }
    };
    // 2026-11-26: accept the {"action": {...}} wrapper the other crates' …ModalityInput uses (this crate parses the bare action)
    let input_json = match serde_json::from_str::<serde_json::Value>(&input_json) { Ok(v) if v.as_object().map_or(false, |o| o.len() == 1 && o.contains_key("action")) => v["action"].to_string(), _ => input_json };
    // RAW-DATA DESIGN LADDER (2026-10-16): see radar/main.rs for the full
    // rationale — refuse a text-only network mention (no real data source)
    // cleanly, before the generic parse produces a raw serde error.
    if let Ok(probe) = serde_json::from_str::<serde_json::Value>(&input_json) {
        let is_analyze = probe.get("type").and_then(|t| t.as_str()) == Some("Analyze");
        let has_data = probe.get("data").map(|d| !d.is_null()).unwrap_or(false);
        if is_analyze && !has_data {
            println!(
                "{}",
                serde_json::json!({"success": false, "error": "No raw network data provided — this call appears to be a text-only mention with no attached data file; real network analysis requires an actual data file"})
            );
            std::process::exit(1);
        }
    }
    let input: NetworkModalityAction = match serde_json::from_str(&input_json) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", serde_json::json!({"success": false, "error": format!("Parse error: {}", e)}));
            std::process::exit(1);
        }
    };
    let rt = tokio::runtime::Runtime::new().expect("Tokio runtime");
    match rt.block_on(execute(input)) {
        Ok(o) => println!("{}", serde_json::to_string(&o).unwrap_or_else(|_| r#"{"success":false,"error":"serialize"}"#.into())),
        Err(e) => {
            println!("{}", serde_json::json!({"success": false, "error": e}));
            std::process::exit(1);
        }
    }
}

/// `--input @<path>`: the host stages oversize inputs (> 100 KB) in a file because a
/// single argv string is capped at 128 KiB (E2BIG). Plain values pass through unchanged.
#[allow(dead_code)]
fn ozone_input_arg(raw: &str) -> String {
    match raw.strip_prefix('@') {
        Some(path) if std::path::Path::new(path).is_file() => std::fs::read_to_string(path).unwrap_or_else(|e| {
            eprintln!("Failed to read staged input {}: {}", path, e);
            std::process::exit(1);
        }),
        _ => raw.to_string(),
    }
}

#[cfg(test)]
mod carried_result_tests {
    use super::*;

    #[test]
    fn typed_results_reach_analysis_only_on_success() {
        let a = results_as_analysis(NetworkModalityOutput { success: true, discovered_hosts: Some(vec![NetworkHost::default()]), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.hosts.len(), 1);
        assert!(results_as_analysis(NetworkModalityOutput { success: false, discovered_hosts: Some(vec![NetworkHost::default()]), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(NetworkModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }
}

#[cfg(test)]
mod traffic_count_tests {
    use super::*;

    #[test]
    fn bytes_are_counted_per_address_and_protocol() {
        let (a, b): (std::net::IpAddr, std::net::IpAddr) = ("10.0.0.1".parse().unwrap(), "10.0.0.2".parse().unwrap());
        let flow = |src, dst, protocol, bytes| pcap::Flow { src, dst, src_port: None, dst_port: None, protocol, packets: 1, bytes, start: 0.0, end: 1.0, tcp_flags: 0 };
        let (talkers, shares) = traffic_counts(&[flow(a, b, 6, 300), flow(b, a, 17, 100)]);
        assert_eq!(talkers.iter().map(|t| (t.ip_address.as_str(), t.bytes_out, t.bytes_in, t.total_flows)).collect::<Vec<_>>(), vec![("10.0.0.1", 300, 100, 2), ("10.0.0.2", 100, 300, 2)]);
        assert_eq!(shares.iter().map(|p| (p.protocol.as_str(), p.byte_count, p.fraction_of_total)).collect::<Vec<_>>(), vec![("TCP", 300, 0.75), ("UDP", 100, 0.25)]);
        assert!(traffic_counts(&[]).0.is_empty());
    }
}

#[cfg(test)]
mod path_analysis_tests {
    use super::*;

    fn nodes_1_to(n: u64) -> Vec<NetworkGraphNode> {
        (1..=n).map(|i| NetworkGraphNode { node_id: i, ..Default::default() }).collect()
    }
    fn link(id: u64, from: u64, to: u64) -> NetworkGraphEdge {
        NetworkGraphEdge { edge_id: id, from_node: from, to_node: to, weight: 1.0, ..Default::default() }
    }
    fn link_ms(id: u64, from: u64, to: u64, latency_ms: Option<f64>) -> NetworkGraphEdge {
        let mut e = link(id, from, to);
        if let Some(ms) = latency_ms { e.properties.insert("avg_latency_ms".into(), serde_json::json!(ms)); }
        e
    }

    #[test]
    fn diamond_two_link_disjoint_paths_are_redundant_and_no_link_is_critical() {
        // Diamond by hand: 1—2 (link 1), 1—3 (link 2), 2—4 (link 3), 3—4 (link 4), hops = 1 each.
        // Exactly two loopless paths exist, 1-2-4 and 1-3-4, both cost 2. They share no link and no
        // inner node (2 vs 3), stretch 2/2 = 1.0 ≤ 1.5 → redundant. Removing any link of the best
        // path 1-2-4 reroutes over the other side at the same cost 2, increase 0 → no critical link.
        let nodes = nodes_1_to(4);
        let edges = vec![link(1, 1, 2), link(2, 1, 3), link(3, 2, 4), link(4, 3, 4)];
        let (result, legacy) = PipelineExecutor::path_analysis_core(&nodes, &edges, 1, 4, "Shortest", None, None, None, None).unwrap();
        assert_eq!(result["request"]["metric_used"], "hops");            // the default, named
        assert_eq!(result["request"]["metric_named_by_input"], false);
        assert_eq!(result["request"]["k_used"], 3);                      // the method's k, named
        assert_eq!(result["request"]["stretch_factor_used"], 1.5);       // the method's factor, named
        assert_eq!(result["k_found"], 2);
        assert_eq!(legacy, vec![vec![1, 2, 4], vec![1, 3, 4]]);
        assert_eq!(result["best_path"]["cost"], 2.0);
        let alt = &result["redundancy"]["alternatives"][0];
        assert_eq!(alt["link_disjoint"], true);
        assert_eq!(alt["node_disjoint_excluding_endpoints"], true);
        assert_eq!(alt["stretch"], 1.0);
        assert_eq!(alt["disjoint_alternative_within_stretch"], true);
        assert_eq!(result["redundancy"]["redundant"], true);
        assert_eq!(result["redundancy"]["qualifying_alternatives"], serde_json::json!([2]));
        let links = result["criticality"]["links"].as_array().unwrap();
        assert_eq!(links.len(), 2);                                      // both best-path links tested
        assert!(links.iter().all(|l| l["critical"] == false));
        assert_eq!(result["criticality"]["single_point_among_found_paths"], serde_json::json!([]));
    }

    #[test]
    fn bridge_link_is_critical_and_there_is_no_disjoint_alternative() {
        // Chain by hand: 1—2 (link 1), 2—3 (link 2), 3—4 (link 3). The only loopless path is
        // 1-2-3-4, cost 3. Removing ANY of its links disconnects the target, so every link is
        // critical; each is on the single path found, so all are single points of failure among
        // the paths found. No alternative exists, so redundancy is "no disjoint alternative".
        let nodes = nodes_1_to(4);
        let edges = vec![link(1, 1, 2), link(2, 2, 3), link(3, 3, 4)];
        let (result, legacy) = PipelineExecutor::path_analysis_core(&nodes, &edges, 1, 4, "CriticalPath", None, Some(2), None, None).unwrap();
        assert_eq!(result["request"]["k_used"], 2);                      // the input's k, used
        assert_eq!(result["k_found"], 1);
        assert_eq!(legacy, vec![vec![1, 2, 3, 4]]);
        assert_eq!(result["redundancy"]["redundant"], false);
        assert_eq!(result["redundancy"]["alternatives"].as_array().unwrap().len(), 0);
        assert_eq!(result["redundancy"]["least_stretch_alternative_rank"], serde_json::Value::Null);
        let links = result["criticality"]["links"].as_array().unwrap();
        assert_eq!(links.len(), 3);                                      // every best-path link tested
        assert!(links.iter().all(|l| l["critical"] == true));
        assert!(links.iter().all(|l| l["when_removed"]["reachable"] == false));
        assert_eq!(result["criticality"]["single_point_among_found_paths"], serde_json::json!([1, 2, 3]));
    }

    #[test]
    fn alternatives_sharing_one_link_are_not_disjoint_and_that_link_is_a_single_point() {
        // By hand: 1—2 (link 1), 2—4 (link 2), 2—3 (link 3), 3—4 (link 4). The loopless paths from
        // 1 to 4 are 1-2-4 (cost 2) and 1-2-3-4 (cost 3). Both go over link 1, so the alternative is
        // neither link-disjoint (shared link 1) nor node-disjoint (shared inner node 2) from the
        // best path; it is reported as the least-stretch non-qualifying alternative (3/2 = 1.5).
        // Link 1 is on every path found: removing it makes the target unreachable → critical.
        // Removing link 2 reroutes over 1-2-3-4 at cost 3 (increase 1) → not critical.
        let nodes = nodes_1_to(4);
        let edges = vec![link(1, 1, 2), link(2, 2, 4), link(3, 2, 3), link(4, 3, 4)];
        let (result, legacy) = PipelineExecutor::path_analysis_core(&nodes, &edges, 1, 4, "RedundantPaths", None, Some(2), None, None).unwrap();
        assert_eq!(result["request"]["k_used"], 2);
        assert_eq!(legacy, vec![vec![1, 2, 4], vec![1, 2, 3, 4]]);
        let alt = &result["redundancy"]["alternatives"][0];
        assert_eq!(alt["link_disjoint"], false);
        assert_eq!(alt["shared_links"], serde_json::json!([1]));
        assert_eq!(alt["node_disjoint_excluding_endpoints"], false);
        assert_eq!(alt["shared_inner_nodes"], serde_json::json!([2]));
        assert_eq!(alt["stretch"], 1.5);                                 // 3 / 2 by hand
        assert_eq!(alt["within_stretch_factor"], true);
        assert_eq!(alt["disjoint_alternative_within_stretch"], false);   // shared link, so it does not qualify
        assert_eq!(result["redundancy"]["redundant"], false);
        assert_eq!(result["redundancy"]["least_stretch_alternative_rank"], 2);
        let links = result["criticality"]["links"].as_array().unwrap();
        assert_eq!(links.len(), 2);                                      // best path 1-2-4 has two links
        let link1 = links.iter().find(|l| l["link"] == 1).unwrap();
        assert_eq!(link1["critical"], true);
        assert_eq!(link1["when_removed"]["reachable"], false);
        assert_eq!(link1["used_by_paths_of_k"], 2);                      // on every path found
        let link2 = links.iter().find(|l| l["link"] == 2).unwrap();
        assert_eq!(link2["critical"], false);
        assert_eq!(link2["when_removed"]["new_cost"], 3.0);
        assert_eq!(link2["when_removed"]["detour_increase"], 1.0);
        assert_eq!(link2["when_removed"]["detour_path_nodes"], serde_json::json!([1, 2, 3, 4]));
    }

    #[test]
    fn unknown_node_id_unreachable_target_fail_with_what_was_found() {
        let nodes = nodes_1_to(3);
        let edges = vec![link(1, 1, 2)];
        let err = PipelineExecutor::path_analysis_core(&nodes, &edges, 1, 99, "Shortest", None, None, None, None).unwrap_err();
        assert!(err.contains("target 99"));
        assert!(err.contains("3 node(s)"));                              // what was found is stated
        let err = PipelineExecutor::path_analysis_core(&nodes, &edges, 42, 2, "Shortest", None, None, None, None).unwrap_err();
        assert!(err.contains("source 42"));
        // the target exists but is disconnected: also a failure, never an empty success
        let err = PipelineExecutor::path_analysis_core(&nodes, &edges, 1, 3, "Shortest", None, None, None, None).unwrap_err();
        assert!(err.contains("no path from 1 to 3"));
        // an empty graph is a failure too
        let err = PipelineExecutor::path_analysis_core(&[], &edges, 1, 2, "Shortest", None, None, None, None).unwrap_err();
        assert!(err.contains("no node"));
    }

    #[test]
    fn latency_metric_uses_stated_values_and_reports_links_without_one() {
        // The diamond with stated latencies: 1—2 = 10 ms, 1—3 = 20 ms, 2—4 = 10 ms, 3—4 = 10 ms.
        // By hand the cheapest path is 1-2-4 (20 ms); the alternative 1-3-4 costs 30 ms, stretch
        // 30/20 = 1.5 ≤ 1.5 → redundant. Removing either best-path link reroutes at 30 ms,
        // increase 10 — 30 is not beyond 20 × 1.5, so neither link is critical.
        let nodes = nodes_1_to(4);
        let edges_full = vec![link_ms(1, 1, 2, Some(10.0)), link_ms(2, 1, 3, Some(20.0)), link_ms(3, 2, 4, Some(10.0)), link_ms(4, 3, 4, Some(10.0))];
        let (result, legacy) = PipelineExecutor::path_analysis_core(&nodes, &edges_full, 1, 4, "AllPaths", Some("avg_latency_ms"), None, None, None).unwrap();
        assert_eq!(result["request"]["metric_used"], "avg_latency_ms");
        assert_eq!(result["best_path"]["nodes"], serde_json::json!([1, 2, 4]));
        assert_eq!(result["best_path"]["cost"], 20.0);
        assert_eq!(legacy, vec![vec![1, 2, 4], vec![1, 3, 4]]);
        assert_eq!(result["redundancy"]["alternatives"][0]["stretch"], 1.5);
        assert_eq!(result["redundancy"]["redundant"], true);
        let links = result["criticality"]["links"].as_array().unwrap();
        assert!(links.iter().all(|l| l["critical"] == false));
        assert!(links.iter().all(|l| l["when_removed"]["detour_increase"] == 10.0));
        assert_eq!(result["unusable_links"], serde_json::json!([]));

        // Now link 4 states NO latency. It is unusable (reported), the alternative 1-3-4 vanishes
        // (k_found = 1), and removing link 1 or link 3 now makes the target unreachable — both are
        // critical, because the graph no longer offers a measurable way around them.
        let edges_broken = vec![link_ms(1, 1, 2, Some(10.0)), link_ms(2, 1, 3, Some(20.0)), link_ms(3, 2, 4, Some(10.0)), link_ms(4, 3, 4, None)];
        let (result, legacy) = PipelineExecutor::path_analysis_core(&nodes, &edges_broken, 1, 4, "AllPaths", Some("avg_latency_ms"), None, None, None).unwrap();
        assert_eq!(result["k_found"], 1);
        assert_eq!(legacy, vec![vec![1, 2, 4]]);
        assert_eq!(result["redundancy"]["redundant"], false);
        let links = result["criticality"]["links"].as_array().unwrap();
        assert!(links.iter().all(|l| l["critical"] == true));
        assert!(links.iter().all(|l| l["when_removed"]["reachable"] == false));
        let unusable = result["unusable_links"].as_array().unwrap();
        assert_eq!(unusable.len(), 1);
        assert!(unusable[0].as_str().unwrap().contains("link 4"));
    }

    #[test]
    fn yen_keeps_earlier_candidates_so_no_shorter_path_is_skipped() {
        // By hand. Two paths of cost 2 — 1-2-5 and 1-3-5 — and one of cost 3 deviating from EACH:
        // 1-2-6-5 leaves the first path at node 2, 1-3-7-5 leaves the second at node 3. The third
        // shortest (1-2-6-5) deviates from the FIRST path, not from the newest one: a search that
        // keeps only the newest path's candidates finds 1-3-7-5 and then nothing, and reports three
        // paths where four exist. Yen's candidate set is kept across rounds, so all four come back
        // in cost order, the tie at cost 3 broken by the node list (2 before 3).
        let nodes = nodes_1_to(7);
        let edges = vec![link(1, 1, 2), link(2, 2, 5), link(3, 1, 3), link(4, 3, 5), link(5, 2, 6), link(6, 6, 5), link(7, 3, 7), link(8, 7, 5)];
        let (result, legacy) = PipelineExecutor::path_analysis_core(&nodes, &edges, 1, 5, "AllPaths", None, Some(4), None, None).unwrap();
        assert_eq!(result["k_found"], 4);
        assert_eq!(result["request"]["every_path_enumeration"], false);
        assert_eq!(result["request"]["k_used"], 4);
        assert_eq!(legacy, vec![vec![1, 2, 5], vec![1, 3, 5], vec![1, 2, 6, 5], vec![1, 3, 7, 5]]);
        assert_eq!(result["k_note"], "all 4 paths the input asked for were found");
    }

    #[test]
    fn all_paths_with_no_count_enumerates_every_loopless_path() {
        // The same graph; the request names every path and states no count: the enumeration runs
        // until no candidate is left (four exist), k_used is null because no k was asked for, and
        // the note says what was done.
        let nodes = nodes_1_to(7);
        let edges = vec![link(1, 1, 2), link(2, 2, 5), link(3, 1, 3), link(4, 3, 5), link(5, 2, 6), link(6, 6, 5), link(7, 3, 7), link(8, 7, 5)];
        let (result, legacy) = PipelineExecutor::path_analysis_core(&nodes, &edges, 1, 5, "AllPaths", None, None, None, None).unwrap();
        assert_eq!(result["k_found"], 4);
        assert_eq!(result["k_used"], serde_json::Value::Null);
        assert_eq!(result["request"]["every_path_enumeration"], true);
        assert_eq!(legacy, vec![vec![1, 2, 5], vec![1, 3, 5], vec![1, 2, 6, 5], vec![1, 3, 7, 5]]);
        assert!(result["k_note"].as_str().unwrap().contains("every loopless path was enumerated until none was left — 4 found"));

        // a label that is not AllPaths and no count: the method's 3, and the note does not call them requested
        let (result, legacy) = PipelineExecutor::path_analysis_core(&nodes, &edges, 1, 5, "Shortest", None, None, None, None).unwrap();
        assert_eq!(result["request"]["k_used"], 3);
        assert_eq!(legacy.len(), 3);
        assert_eq!(result["k_note"], "the input named no count: the method's 3 shortest loopless paths were computed and all were found; a count goes in requested_paths");
    }
}

#[cfg(test)]
mod segment_tests {
    use super::*;
    #[test]
    fn members_services_and_boundary_come_from_the_edges() {
        let n = |id: u64, t: NetworkNodeType| NetworkGraphNode { node_id: id, node_type: t, ..Default::default() };
        let e = |a: u64, b: u64| NetworkGraphEdge { from_node: a, to_node: b, ..Default::default() };
        // VLAN 1 holds host 2 and router 3; host 2 runs service 4; router 3 also reaches host 5 outside
        let nodes = vec![n(1, NetworkNodeType::VLANNode), n(2, NetworkNodeType::HostNode), n(3, NetworkNodeType::RouterNode), n(4, NetworkNodeType::ServiceNode), n(5, NetworkNodeType::HostNode)];
        let edges = vec![e(1, 2), e(3, 1), e(2, 4), e(3, 5)];
        let s = segment_from_edges(&nodes, &edges, 1);
        assert_eq!((s.host_count, s.service_count, s.boundary_devices.clone(), s.is_isolated), (1, 1, vec![3], false));
        assert!(segment_from_edges(&nodes, &edges[..3], 1).is_isolated);
    }
}
