//! GeospatialSensing — Pipeline #117
//!
//! Geographic and spatial intelligence: vector features, raster terrain,
//! routing, spatial indexing, coordinate transforms, geocoding, coverage
//! analysis, terrain modeling (DSM/DTM), map tile management, and
//! geospatial relationship inference.
//!
//! CROSS-LINKS:
//!   100 (Text)     → place names, addresses, geographic descriptions
//!   109 (3D)       → 3D scenes geo-referenced on terrain
//!   115 (Depth)    → LiDAR terrain models, UAV point clouds
//!   117 is the anchor for: Radar (124) coverage maps, Sonar (125) bathymetry,
//!                          EM (118) propagation coverage, IMU (116) trajectories,
//!                          BCI (119) mobile session locations
//!
//! STORAGE: ZSEI containers under /Modalities/Geospatial/

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[path = "../../shared/source_graph.rs"]
mod source_graph; // 2026-12-13: edit the file on the graph
#[path = "../../shared/not_stated.rs"]
mod not_stated; // 2026-12-16: a value the source did not state is absent, and the text says so
#[path = "../../shared/supplied_records.rs"]
mod supplied_records; // 2026-12-03: unread supplied lists become SuppliedRecord nodes
#[path = "../../shared/xml.rs"]
mod xml;   // 2026-11-26: shared native XML reader (GPX / KML)
mod netcdf;   // 2026-12-16: native netCDF classic reader (CDF-1 / 2 / 5; netCDF-4 kept with the gap listed)
mod roadnet;   // 2026-12-15: road network (junctions and stretches) from the stated routes
mod geodesy;   // 2026-11-25: native geodesy + GeoJSON validity (replaces pyproj/shapely in autotool_geo)
use std::env;

/// Byte-bounded prefix that never splits a UTF-8 character. A raw byte slice
/// panics when the cut lands inside a multi-byte character.
fn prefix_chars_safe(s: &str, max_bytes: usize) -> &str {
    let mut end = max_bytes.min(s.len());
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}
#[path = "../../../../shared/contracts/k_validation.rs"]
#[allow(dead_code)]
mod k_validation; // the one vote primitive
#[path = "../../shared/judge.rs"]
mod judge; // yes/no strength-N judgement sites
#[path = "../../shared/graph_enrich.rs"]
mod graph_enrich; // the judged pass of a two-pass graph (2026-12-18): keep the creation, merge the rebuilt graph
#[path = "../../shared/link_handler.rs"]
mod link_handler;

#[path = "../../shared/semantic_relations.rs"]
mod semantic_relations;

#[path = "../../shared/window_batch.rs"]
mod window_batch; // E9: batches sized to the reading model window
#[path = "../../shared/capture.rs"]
mod capture;

#[path = "../../shared/ozone_serve.rs"]
mod ozone_serve;
#[path = "../../shared/stream_ui.rs"]
mod stream_ui;   // 2026-11-26: StreamToUI streams the stored graph through the host node-event bridge
#[path = "../../shared/llm_review.rs"]
mod llm_review;   // 2026-11-27: model replies that cannot be read are captured for review

// Geometric engine (fork D, 2026-10-31, compiles 2026-12-14): spatial relations from geometry,
// grid index, GeoJSON/WKT/CSV readers, EPSG:4326<->3857. Pure, no new dependencies.
mod geometry;
mod textgeo;   // 2026-12-14: WKT / CSV points / GeoPackage
mod osm;   // 2026-11-27: native OSM XML reader
mod crs;   // 2026-11-27: native inverse projections (TM / UTM, Web Mercator, LCC) on WGS 84 / GRS 1980
mod shp;   // 2026-11-27: native ESRI Shapefile reader (.shp / .dbf / .prj)
mod dem;   // 2026-12-03: native ESRI ASCII elevation grid + 3x3 terrain derivatives
use geometry::SpatialParams;

// ─────────────────────────────────────────────────────────────────────────────
// INPUT TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum GeoModalityAction {
    /// 2026-11-25 (EDITED, compiles, unit tests pass 2026-12-14): NATIVE GeoJSON study — EVERY feature (no cap): geometry type, shapely-style validity with the reason, WGS84 area (authalic
    /// sphere) and perimeter/length (Vincenty), planar centroid. Replaces pyproj + shapely in graph-mcp autotool_geo.
    GeoStudy { file_path: String },
    /// Link this modality graph to another modality's graph (bidirectional RelatedTo, idempotent).
    LinkToModality { source_graph_id: u64, target_graph_id: u64, target_modality: String, relationship: serde_json::Value },
    /// Analyze geospatial data
    Analyze {
        data: GeoDataSource,
        extract_features: bool,
        build_topology: bool,
        compute_terrain: bool,
        extract_routes: bool,
    },
    /// Create a graph from analysis result
    CreateGraph {
        analysis: GeoAnalysisResult,
        project_id: u64,
        /// Geometric-pass tunables (fork D); absent = the recorded defaults.
        #[serde(default)]
        spatial: Option<SpatialParams>,
        // 2026-11-30: the `structural_only` flag (2026-11-26) is REMOVED — it gave the graph tool a hook-less SECOND graph beside this pipeline's
        // one graph (operator ruling: one graph per file; GRAPH_PATH_DIVERGENCE_REVIEW §8). A caller still sending it is ignored by serde.,
        /// 2026-12-03: judge the relationships a measurement only NOMINATES (strength-N yes/no). Default false; the host sets it.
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
    /// Update graph with new features
    UpdateGraph {
        graph_id: u64,
        updates: Vec<GeoUpdate>,
        project_id: u64,
    },
    /// 2026-12-01 (E10 leftover: the place-reference extractor had no caller): read a TEXT (whole, in reading-window spans) and return the place references it names — name + type,
    /// NO coordinates (positions come from a geocoder tool: the `Geocode` action, or a tool the capability-gap path creates; none is guessed here).
    ExtractPlaceReferences {
        text: String,
    },
    /// 2026-12-03: the place names a text refers to → the real geocoder (geospatial-mcp) → a graph of `GeocodedPlace` nodes, each stating the name it was looked up under.
    GeocodeReferences {
        text: String,
        project_id: u64,
    },
    /// Geocode an address or place name
    Geocode {
        query: String,
        limit: u32,
    },
    /// Reverse geocode from coordinates
    ReverseGeocode {
        lat: f64, lon: f64,
        radius_m: f64,
    },
    /// Compute route between points.
    /// 2026-12-25 (master prompt 0.14, W1.3e): the route follows `ConnectsTo` edges only, and each waypoint is joined to the network at a node within twice the distance of
    /// the nearest one; `judge` asks each candidate at `geo:route_snap` and the nearest confirmed one is the snap (default false: the nearest one, and the result says so).
    ComputeRoute {
        graph_id: u64,
        waypoints: Vec<GeoPoint>,
        mode: RoutingMode,
        options: RouteOptions,
        #[serde(default)]
        judge: bool,
    },
    /// Spatial query: find features within area
    SpatialQuery {
        graph_id: u64,
        query: SpatialQueryType,
    },
    /// Transform coordinates between CRS
    TransformCoordinates {
        points: Vec<GeoPoint>,
        from_crs: String,
        to_crs: String,
    },
    /// Compute terrain analysis (slope, aspect, viewshed)
    TerrainAnalysis {
        graph_id: u64,
        analysis_type: TerrainAnalysisType,
        params: TerrainAnalysisParams,
    },
    /// Compute coverage / service area from a location
    CoverageAnalysis {
        graph_id: u64,
        origin: GeoPoint,
        mode: RoutingMode,
        time_minutes: Option<f32>,
        distance_m: Option<f32>,
    },
    /// Overlay two geographic datasets
    Overlay {
        graph_id_a: u64,
        graph_id_b: u64,
        operation: OverlayOperation,
        project_id: u64,
    },
    /// Compute change detection between two temporal layers
    TemporalChange {
        before_graph_id: u64,
        after_graph_id: u64,
        change_type: GeoChangeType,
    },
    /// Build spatial index
    BuildSpatialIndex { graph_id: u64, index_type: GeoIndexType },
    /// Query graph
    QueryGraph { graph_id: u64, query: GeoGraphQuery },
    /// Retrieve full graph for Context Viewer
    GetGraph { graph_id: u64 },
    /// Trigger ZSEI semantic hooks
    TriggerSemanticHook { graph_id: u64, hook: GeoSemanticHook },
    /// Export geospatial products
    ExportProduct { graph_id: u64, format: GeoExportFormat },
    /// Stream to UI
    StreamToUI { graph_id: u64, session_id: String, display_mode: GeoDisplayMode },
    /// Headless processing (AGI-first)
    HeadlessProcess { graph_id: u64, operations: Vec<GeoHeadlessOp> },
}

// ─────────────────────────────────────────────────────────────────────────────
// DATA SOURCES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GeoDataSource {
    /// GeoJSON feature collection
    GeoJSON { file_path: String },
    /// Shapefile (.shp + sidecar files)
    Shapefile { file_path: String, crs: Option<String> },
    /// KML/KMZ
    KML { file_path: String },
    /// GPX track / waypoints
    GPX { file_path: String },
    /// OpenStreetMap PBF or XML
    OSM { file_path: String, extract_features: Vec<OSMFeatureType> },
    /// Raster: GeoTIFF elevation / imagery
    GeoTIFF {
        file_path: String,
        band_interpretation: RasterBandInterpretation,
    },
    /// DEM (SRTM, ALOS, Copernicus)
    DEM {
        file_path: String,
        vertical_datum: VerticalDatum,
        horizontal_crs: String,
    },
    /// WMS / WMTS tile URL
    WebMapService {
        url: String,
        layer: String,
        crs: String,
        bbox: [f64; 4],             // [min_lon, min_lat, max_lon, max_lat]
    },
    /// WFS (Web Feature Service) URL
    WebFeatureService {
        url: String,
        type_name: String,
        bbox: Option<[f64; 4]>,
    },
    /// PostGIS / GeoPackage
    GeoPackage { file_path: String, layers: Vec<String> },
    /// CSV with lat/lon columns
    CSVPoints {
        file_path: String,
        lat_col: String, lon_col: String,
        alt_col: Option<String>,
        delimiter: char,
    },
    /// NetCDF (climate, oceanographic)
    NetCDF { file_path: String, variable: String },
    /// Live GPS stream
    LiveGPS { endpoint: String, protocol: GPSProtocol },
    /// GeoJSON given inline (RFC 7946, legacy crs member honoured)
    GeoJSONText { text: String },
    /// WKT / EWKT given inline (POINT, LINESTRING, POLYGON, MULTI*)
    WKT { text: String, crs: Option<String> },
    /// Multiple sources combined
    MultiSource { sources: Vec<GeoDataSource>, merge_strategy: MergeStrategy },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OSMFeatureType { Roads, Buildings, Landuse, Water, Railways, Boundaries, POI, Natural, All }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RasterBandInterpretation { #[default] Elevation, NDVI, RGB, Grayscale, Classification, Temperature, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum VerticalDatum { #[default] EGM96, EGM2008, NAVD88, MSL, Ellipsoidal, WGS84, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GPSProtocol { NMEA, UBX, SiRF, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MergeStrategy { Union, Clip, Filter, Priority }

// ─────────────────────────────────────────────────────────────────────────────
// CORE GEOMETRY TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct GeoPoint {
    pub lon: f64, pub lat: f64,
    pub alt_m: Option<f64>,
    pub crs: Option<String>,    // default WGS84 EPSG:4326
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoLineString {
    pub points: Vec<GeoPoint>,
    pub length_m: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoPolygon {
    pub exterior: Vec<GeoPoint>,
    pub holes: Vec<Vec<GeoPoint>>,
    pub area_m2: f64,
    pub perimeter_m: f64,
    pub centroid: GeoPoint,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoBoundingBox {
    pub min_lon: f64, pub min_lat: f64,
    pub max_lon: f64, pub max_lat: f64,
    pub min_alt: Option<f64>, pub max_alt: Option<f64>,
}

impl GeoBoundingBox {
    pub fn contains(&self, p: &GeoPoint) -> bool {
        p.lon >= self.min_lon && p.lon <= self.max_lon
            && p.lat >= self.min_lat && p.lat <= self.max_lat
    }

    pub fn area_km2(&self) -> f64 {
        let dlat = (self.max_lat - self.min_lat).abs();
        let dlon = (self.max_lon - self.min_lon).abs();
        let mid_lat = (self.min_lat + self.max_lat) / 2.0;
        let km_per_deg_lat = 111.32;
        let km_per_deg_lon = 111.32 * mid_lat.to_radians().cos();
        dlat * km_per_deg_lat * dlon * km_per_deg_lon
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS RESULT
// ─────────────────────────────────────────────────────────────────────────────

/// Two dated versions of a feature, named as `Region/<id>`, `Location/<id>`, `POI/<id>`, `Route/<id>`
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GeoVersionChange {
    pub from: String,
    pub to: String,
    pub from_date: String,
    pub to_date: String,
}

/// The elevation model a feature was derived from
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GeoTerrainSource {
    pub feature: String,
    pub dem: String,
}

/// Statements a source makes; `neighbor_distance_m` is the caller's neighbour rule (none = no neighbours)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GeoStatedLinks {
    pub versions: Vec<GeoVersionChange>,
    pub terrain_sources: Vec<GeoTerrainSource>,
    pub neighbor_distance_m: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoAnalysisResult {
    pub analysis_id: u64,
    pub source_description: String,
    /// 2026-12-16: a netCDF file read whole (dimensions, attributes, every variable with its attributes and values or summary, gaps); the graph carries it as a record
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub netcdf: Option<serde_json::Value>,

    // SPATIAL EXTENT
    pub bounding_box: GeoBoundingBox,
    pub crs: String,
    pub feature_count: u64,

    // VECTOR FEATURES
    pub locations: Vec<GeoLocation>,
    pub regions: Vec<GeoRegion>,
    pub routes: Vec<GeoRoute>,
    pub boundaries: Vec<GeoBoundary>,
    pub pois: Vec<PointOfInterest>,
    pub trajectories: Vec<GeoTrajectory>,

    // RASTER / TERRAIN
    pub terrain_models: Vec<TerrainModel>,
    pub elevation_profiles: Vec<ElevationProfile>,
    pub raster_layers: Vec<RasterLayer>,

    // TOPOLOGY
    pub topology: Option<GeoTopology>,
    pub connectivity_graph: Vec<RoadNetworkEdge>,

    // ANALYSIS PRODUCTS
    pub coverage_areas: Vec<CoverageArea>,
    pub viewsheds: Vec<Viewshed>,
    pub flood_zones: Vec<FloodZone>,
    pub change_regions: Vec<GeoChangeRegion>,

    // GEOCODING
    pub geocoded_places: Vec<GeocodedPlace>,

    // METADATA
    pub data_sources: Vec<String>,
    pub acquisition_date: Option<String>,
    pub resolution_m: Option<f32>,
    pub processing_notes: Vec<String>,
    /// fork H 2026-12-03
    #[serde(default)]
    pub stated_links: GeoStatedLinks,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoLocation {
    pub location_id: u64,
    pub name: Option<String>,
    pub location_type: LocationType,
    pub point: GeoPoint,
    pub accuracy_m: Option<f32>,
    pub elevation_m: Option<f64>,
    pub address: Option<GeoAddress>,
    pub properties: HashMap<String, serde_json::Value>,
    pub tags: Vec<String>,
    pub timestamp: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum LocationType {
    #[default] Unknown,
    Building, Intersection, POI, Airport, Port, RailStation, BusStop,
    Hospital, School, Government, Emergency, Industrial, Residential,
    Park, Forest, Beach, Mountain, Lake, River,
    Antenna, Tower, Sensor, Vehicle, Person, Asset, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoAddress {
    pub street: Option<String>,
    pub house_number: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub country: Option<String>,
    pub postal_code: Option<String>,
    pub country_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoRegion {
    pub region_id: u64,
    pub name: Option<String>,
    pub region_type: RegionType,
    pub polygon: GeoPolygon,
    pub area_km2: f64,
    pub population: Option<u64>,
    pub properties: HashMap<String, serde_json::Value>,
    pub admin_level: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RegionType {
    #[default] Unknown,
    Country, State, Province, County, City, District, Neighborhood,
    Parcel, LandUse, ZoningArea, WatershedBasin, NaturalArea, ProtectedArea,
    MilitaryZone, MaritimeZone, AirspaceZone, CoverageZone, Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoRoute {
    pub route_id: u64,
    pub name: Option<String>,
    pub route_type: RouteType,
    pub geometry: GeoLineString,
    pub waypoints: Vec<GeoPoint>,
    pub length_m: f64,
    pub duration_sec: Option<f64>,
    pub speed_kmh: Option<f32>,
    pub elevation_gain_m: Option<f64>,
    pub elevation_loss_m: Option<f64>,
    pub road_class: Option<RoadClass>,
    pub surface_type: Option<SurfaceType>,
    pub is_bidirectional: bool,
    pub max_speed_kmh: Option<f32>,
    pub properties: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RouteType { #[default] Unknown, Road, Path, Footway, Cycleway, Rail, Waterway, AirCorridor, Pipeline, PowerLine, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RoadClass { #[default] Unknown, Motorway, Trunk, Primary, Secondary, Tertiary, Residential, ServiceRoad, Track, Path }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum SurfaceType { #[default] Unknown, Paved, Asphalt, Concrete, Gravel, Dirt, Sand, Grass, Snow, Water }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoBoundary {
    pub boundary_id: u64,
    pub name: Option<String>,
    pub boundary_type: BoundaryType,
    pub geometry: GeoLineString,
    pub left_region_id: Option<u64>,
    pub right_region_id: Option<u64>,
    pub admin_level: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum BoundaryType { #[default] Unknown, Administrative, Natural, Coastline, WaterBody, ZoningBoundary, PropertyLine, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PointOfInterest {
    pub poi_id: u64,
    pub name: String,
    pub poi_type: String,
    pub point: GeoPoint,
    pub address: Option<GeoAddress>,
    pub osm_tags: HashMap<String, String>,
    pub rating: Option<f32>,
    pub opening_hours: Option<String>,
    pub website: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoTrajectory {
    pub trajectory_id: u64,
    pub entity_id: Option<String>,
    pub entity_type: Option<String>,
    pub points: Vec<TrajectoryPoint>,
    pub start_time: f64,
    pub end_time: f64,
    pub total_distance_m: f64,
    pub mean_speed_ms: Option<f32>,
    pub max_speed_ms: Option<f32>,
    pub bounding_box: GeoBoundingBox,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TrajectoryPoint {
    pub timestamp: f64,
    pub point: GeoPoint,
    pub speed_ms: Option<f32>,
    pub heading_deg: Option<f32>,
    pub accuracy_m: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TerrainModel {
    pub model_id: u64,
    pub model_type: TerrainModelType,
    pub bounding_box: GeoBoundingBox,
    pub resolution_m: f32,
    pub cell_count_x: u32, pub cell_count_y: u32,
    pub min_elevation_m: f64, pub max_elevation_m: f64, pub mean_elevation_m: f64,
    pub vertical_datum: VerticalDatum,
    pub crs: String,
    pub file_path: Option<String>,      // stored as GeoTIFF
    pub slope_stats: Option<SlopeStats>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum TerrainModelType { #[default] DSM, DTM, CHM, Bathymetry, IceSurface, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SlopeStats {
    pub mean_slope_deg: f32,
    pub max_slope_deg: f32,
    pub flat_fraction: f32,         // fraction < 5°
    pub steep_fraction: f32,        // fraction > 30°
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ElevationProfile {
    pub profile_id: u64,
    pub route_id: Option<u64>,
    pub samples: Vec<(f64, f64)>,    // (distance_m, elevation_m)
    pub total_length_m: f64,
    pub min_elevation_m: f64, pub max_elevation_m: f64,
    pub cumulative_gain_m: f64, pub cumulative_loss_m: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RasterLayer {
    pub layer_id: u64,
    pub name: String,
    pub band_interpretation: RasterBandInterpretation,
    pub bounding_box: GeoBoundingBox,
    pub resolution_m: f32,
    pub width_px: u32, pub height_px: u32,
    pub min_value: f64, pub max_value: f64, pub mean_value: f64,
    pub no_data_value: Option<f64>,
    pub crs: String,
    pub file_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoTopology {
    pub node_count: u32,
    pub edge_count: u32,
    pub connected_components: u32,
    pub has_cycles: bool,
    /// not tested for region adjacency: absent rather than asserted
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_planar: Option<bool>,
    /// pairs of region ids whose boundaries share a vertex as the file states it
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adjacent: Vec<(u64, u64)>,
    pub longest_path_m: Option<f64>,
    pub diameter_m: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RoadNetworkEdge {
    pub edge_id: u64,
    pub from_node_id: u64, pub to_node_id: u64,
    pub route_id: u64,
    pub length_m: f64,
    pub travel_time_sec: Option<f64>,
    pub road_class: RoadClass,
    pub is_directed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CoverageArea {
    pub coverage_id: u64,
    pub origin: GeoPoint,
    pub polygon: GeoPolygon,
    pub coverage_type: CoverageType,
    pub reachable_area_km2: f64,
    pub time_or_distance_limit: f64,
    pub unit: String,               // "minutes" | "meters"
    pub mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum CoverageType { #[default] Isochrone, Isodistance, SignalCoverage, VisibilityCone, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Viewshed {
    pub viewshed_id: u64,
    pub observer_point: GeoPoint,
    pub observer_height_m: f32,
    pub max_range_m: f32,
    pub visible_area_km2: f32,
    pub visible_fraction: f32,
    pub polygon: GeoPolygon,
    pub terrain_model_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FloodZone {
    pub zone_id: u64,
    pub zone_type: FloodZoneType,
    pub return_period_years: Option<u32>,
    pub water_depth_m: Option<f32>,
    pub polygon: GeoPolygon,
    pub risk_level: RiskLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum FloodZoneType { #[default] Unknown, AEZ_100yr, AEZ_500yr, Floodway, Coastal, RiverFloodplain, Custom(String) }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RiskLevel { #[default] None, Low, Moderate, High, VeryHigh }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoChangeRegion {
    pub change_id: u64,
    pub change_type: GeoChangeType,
    pub before_date: Option<String>,
    pub after_date: Option<String>,
    pub polygon: GeoPolygon,
    pub area_changed_km2: f64,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GeoChangeType { #[default] Unknown, LandUseChange, BuildingChange, VegetationChange, WaterBodyChange, RoadChange, InfrastructureChange, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeocodedPlace {
    pub place_id: u64,
    pub query: String,
    pub point: GeoPoint,
    pub display_name: String,
    pub address: GeoAddress,
    pub place_type: String,
    /// 2026-12-01 (no self-reported scores): was a model-made 0–1 "importance" (0.5 when omitted) and a hard-coded 1.0 on reverse geocoding;
    /// absent unless a real geocoder supplies one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub importance: Option<f32>,
    pub bounding_box: Option<GeoBoundingBox>,
    /// 2026-12-25 (master prompt 0.14, W1.3e): the passage of the text the reference was read from, kept on each result, so the judged pass can ask whether the text means THIS result
    /// (the geocoder answers one name with several places, and nobody chose)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// ROUTING TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum RoutingMode { #[default] Driving, Walking, Cycling, Transit, Truck, Emergency, Maritime, Aviation, Custom(String) }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RouteOptions {
    pub avoid_tolls: bool,
    pub avoid_highways: bool,
    pub avoid_ferries: bool,
    pub avoid_unpaved: bool,
    pub max_slope_deg: Option<f32>,
    pub vehicle_weight_tons: Option<f32>,
    pub vehicle_height_m: Option<f32>,
    pub departure_time: Option<f64>,
}

// ─────────────────────────────────────────────────────────────────────────────
// ANALYSIS PARAMETER TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SpatialQueryType {
    WithinBBox { bbox: GeoBoundingBox },
    WithinRadius { center: GeoPoint, radius_m: f64 },
    WithinPolygon { polygon: GeoPolygon },
    NearestN { point: GeoPoint, n: u32, feature_type: Option<String> },
    Intersects { geometry: GeoPolygon },
    ContainsPoint { point: GeoPoint },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TerrainAnalysisType { Slope, Aspect, Hillshade, TRI, TPI, Roughness, Viewshed, HydrologicFill, WatershedDelineation, Curvature }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TerrainAnalysisParams {
    pub z_factor: f32,
    pub observer_height_m: f32,
    pub observer_point: Option<GeoPoint>,
    pub sun_azimuth_deg: f32,
    pub sun_altitude_deg: f32,
    pub max_distance_m: Option<f32>,
    /// 2026-12-03: the elevation grid to analyse (ESRI ASCII grid, projected, horizontal unit = vertical unit)
    #[serde(default)]
    pub dem_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OverlayOperation { Union, Intersection, Difference, SymmetricDifference, Clip, Erase, Identity }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GeoIndexType { RTree, Quadtree, Hilbert, KDTree, Grid }

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH NODE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GeoNodeType {
    /// One supplied analysis item with no typed node of its own yet (shared/supplied_records.rs).
    SuppliedRecord,
    #[default] GeoScene,            // root
    LocationNode,                   // point location
    RegionNode,                     // polygon region
    FeatureNode,                    // one source feature that owns several polygon parts
    RouteNode,                      // linear route/road/path
    BoundaryNode,                   // boundary line
    POINode,                        // point of interest
    TrajectoryNode,                 // movement path
    TrajectoryPointNode,           // single trajectory fix
    TerrainModelNode,               // DSM/DTM
    ElevationProfileNode,          // route elevation profile
    RasterLayerNode,                // raster layer
    CoverageAreaNode,               // isochrone/coverage polygon
    ViewshedNode,                   // visibility analysis
    FloodZoneNode,                  // flood risk zone
    ChangeRegionNode,              // detected land change
    GeocodedPlaceNode,             // geocoder result
    NetworkNodeGeo,                 // road network intersection
    NetworkEdgeGeo,                 // road network segment
    TopologyNode,                   // topological analysis result
    CrossModalOverlayNode,         // placeholder for cross-modal overlay
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoGraphNode {
    pub node_id: u64,
    pub node_type: GeoNodeType,
    pub content: String,

    // GEO-SPECIFIC
    pub point: Option<GeoPoint>,
    pub bounding_box: Option<GeoBoundingBox>,
    pub area_km2: Option<f64>,
    pub length_m: Option<f64>,
    pub elevation_m: Option<f64>,
    pub region_type: Option<String>,
    pub route_type: Option<String>,
    pub poi_type: Option<String>,
    pub admin_level: Option<u8>,
    pub name: Option<String>,
    pub timestamp: Option<f64>,
    // DATA since 2026-12-06: the feature's own attributes (GeoJSON properties). `UpdateGraph` adds a feature with them and sets
    // them. None were kept on a node before (the `attributes` field below is the node's geometry and provenance, not the feature's).
    #[serde(default)]
    pub properties: HashMap<String, serde_json::Value>,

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

    /// Geometry and provenance attributes (fork D): `geom` (exact shape + frame),
    /// `geom_box` (enclosing box for the host spatial pass), `geom_provenance`.
    #[serde(default)]
    pub attributes: HashMap<String, serde_json::Value>,
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH EDGE TYPES
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GeoEdgeType {
    // ── STRUCTURAL ──
    #[default] Contains, Precedes, PartOf,

    // ── GEOGRAPHIC RELATIONSHIPS ──
    LocatedAt,                  // feature at location
    LocatedIn,                  // feature inside region
    Borders,                    // regions share a boundary
    Overlaps,                   // regions partially overlap
    Intersects,                 // geometries cross
    Adjacent,                   // features share a border
    ConnectsTo,                 // routes connect at nodes
    RoutesThrough,              // route passes through region/location
    ElevationAffects,           // terrain affects route/coverage
    ContainsPOI,                // region contains POI
    ServedBy,                   // location served by route/POI
    TrajectoryPassesThrough,    // trajectory passes through region
    VisibleFrom,                // visible from observer (viewshed)
    WithinFloodZone,            // location within flood zone
    AdministrativePartOf,      // administrative hierarchy
    ChangedTo,                  // region changed from state A to B
    GeocodedFrom,              // geocoded result from text query
    NeighborOf,                 // spatial neighbors
    DerivedFromTerrain,        // feature derived from DEM analysis
    OnRoute,                    // location is on route
    HasElevationProfile,        // route has elevation profile

    // ── GEOMETRIC (fork D): computed from geometry, never from a model ──
    /// feature wholly inside another (polygon-in-polygon, holes honoured)
    Within,
    /// inverse of Within (available to queries; the graph stores Within)
    Encloses,
    /// point features closer than the recorded near_radius_m
    NearTo,

    // ── CROSS-MODAL ──
    /// Text (100) place name → location
    DescribedByText,
    /// 3D scene placed on geo (109)
    Anchors3DScene,
    /// Depth point cloud on geo (115)
    AnchorDepthCloud,
    /// Radar coverage map on geo (124)
    OverlaysRadarCoverage,
    /// Sonar bathymetry on geo (125)
    OverlaysSonarBathymetry,
    /// EM coverage map on geo (118)
    OverlaysEMCoverage,
    /// IMU trajectory on geo (116)
    AnchorIMUTrajectory,
    /// Emitter location from EM/radar (118/124)
    ContainsEmitter,
    /// Robot navigation in this area (121)
    NavigationAreaFor,

    // ── UNIVERSAL SEMANTIC ──
    Performs, Affects, Implies, Contradicts, Elaborates, Summarizes, Supports,
    TemporalPrecedes, TemporalFollows, CausedBy, Enables, Prevents,
    FunctionalRole, InstanceOf,
    DerivedFrom, VersionOf, RefinesTo, ForkedFrom, SimilarTo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoGraphEdge {
    pub edge_id: u64,
    pub from_node: u64, pub to_node: u64,
    pub edge_type: GeoEdgeType,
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
pub struct GeoGraph {
    pub graph_id: u64, pub project_id: u64,
    pub source_description: String,
    pub nodes: Vec<GeoGraphNode>,
    pub edges: Vec<GeoGraphEdge>,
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
pub enum GeoGraphQuery {
    NodeDetail { node_id: u64 },
    FeaturesInBBox { bbox: GeoBoundingBox },
    NearestFeatures { point: GeoPoint, radius_m: f64 },
    RegionsByType { region_type: String },
    RoutesBetween { from_node_id: u64, to_node_id: u64 },
    POIsOfType { poi_type: String },
    TrajectoriesInRegion { region_node_id: u64 },
    CrossModalLinks { node_id: u64 },
    AdminHierarchy { location_node_id: u64 },
    AGIActivity, AllNodes, AllEdges,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GeoSemanticHook {
    OnGraphCreated,
    OnInferRelationships,
    OnEdgeCompletion,
    OnCrossModalityLink { target_modality: String, target_graph_id: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GeoExportFormat {
    GeoJSON, Shapefile, KML, KMZ, GeoPackage,
    GeoTIFF_Raster, CSV_Points, GPX_Route,
    OSM_XML, MVT_Tiles, FlatGeobuf, TopoJSON,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GeoDisplayMode {
    BaseMap,                // vector map tiles
    SatelliteImagery,       // raster imagery
    TerrainShading,         // hillshade + elevation
    HeatMap,                // density / value heatmap
    RoutePlanner,           // interactive routing
    CoverageMap,            // isochrone / coverage overlay
    SpatialAnalysis,        // slope, aspect, viewshed
    TimeAnimation,          // temporal feature animation
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GeoUpdate {
    AddFeature { feature: GeoFeatureGeneric },
    RemoveFeature { feature_id: u64 },
    MoveLocation { location_id: u64, new_point: GeoPoint },
    UpdateProperties { node_id: u64, properties: HashMap<String, serde_json::Value> },
    AddTrajectoryPoints { trajectory_id: u64, points: Vec<TrajectoryPoint> },
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoFeatureGeneric {
    pub feature_id: u64,
    pub feature_type: String,
    pub geometry_type: String,      // "Point", "LineString", "Polygon"
    pub properties: HashMap<String, serde_json::Value>,
    pub point: Option<GeoPoint>,
    pub line: Option<GeoLineString>,
    pub polygon: Option<GeoPolygon>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GeoHeadlessOp {
    BuildRoutingGraph,
    ComputeAllElevationProfiles,
    RebuildSpatialIndex { index_type: GeoIndexType },
    CrossOverlayWith { other_graph_id: u64, operation: OverlayOperation },
    ExportLayer { layer_type: String, format: GeoExportFormat, path: String },
    AnnotateFromText { text_node_ids: Vec<u64> },
}

// ─────────────────────────────────────────────────────────────────────────────
// OUTPUT
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GeoModalityOutput {
    /// how a value was obtained when the input did not state everything: method, default or assumption used
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    pub success: bool,
    /// Set when a graph save failed. The graph built in this run is still returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_error: Option<String>,
    /// 2026-11-25: native GeoJSON study (GeoStudy)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geo_study: Option<serde_json::Value>,
    /// 2026-12-01: ExtractPlaceReferences result — `{name, type}` per reference (no coordinates)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_references: Option<Vec<serde_json::Value>>,
    pub graph_id: Option<u64>,
    pub graph: Option<GeoGraph>,
    pub analysis: Option<GeoAnalysisResult>,
    pub geocoded: Option<Vec<GeocodedPlace>>,
    pub route: Option<GeoRoute>,
    pub spatial_results: Option<Vec<u64>>,   // node_ids matching spatial query
    pub transformed_points: Option<Vec<GeoPoint>>,
    pub terrain_result: Option<RasterLayer>,
    pub coverage_area: Option<CoverageArea>,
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
    DerivedFromModalityGraph(u64), DerivedFromFile(String), DerivedFromAMT,
    DerivedFromBlueprint(u32), DerivedFromMethodology(u64),
    DerivedFromCrossModal, DerivedFromHook, VersionOf(u32), ForkedFrom(u64),
    /// computed from the stored geometry (fork D)
    DerivedFromGeometry,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum GraphStateType { #[default] Created, SemanticEnriched, CrossLinked, Stable, Updated, ReValidating, Archived }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphStateTransition { pub from: GraphStateType, pub to: GraphStateType, pub timestamp: String, pub triggered_by_step: Option<u32> }

// ─────────────────────────────────────────────────────────────────────────────
// COORDINATE MATH UTILITIES
// ─────────────────────────────────────────────────────────────────────────────

/// Haversine distance in meters between two WGS84 points
/// Node position for indexing / matching: its point, else its bounding-box centre.
fn node_pos(n: &GeoGraphNode) -> Option<GeoPoint> {
    n.point.clone().or_else(|| n.bounding_box.as_ref().map(|b| GeoPoint { lon: (b.min_lon + b.max_lon) / 2.0, lat: (b.min_lat + b.max_lat) / 2.0, alt_m: None, crs: None }))
}

/// Feature-level change between two graphs (TemporalChange). Identity = (node type, name) when named, else exact coordinates.
fn temporal_change(before: &[GeoGraphNode], after: &[GeoGraphNode], kind: &GeoChangeType) -> serde_json::Value {
    let want = match kind {
        GeoChangeType::Unknown => None,
        GeoChangeType::LandUseChange => Some("landuse".to_string()),
        GeoChangeType::BuildingChange => Some("building".to_string()),
        GeoChangeType::VegetationChange => Some("vegetation".to_string()),
        GeoChangeType::WaterBodyChange => Some("water".to_string()),
        GeoChangeType::RoadChange => Some("road".to_string()),
        GeoChangeType::InfrastructureChange => Some("infrastructure".to_string()),
        GeoChangeType::Custom(s) => Some(s.to_lowercase()),
    };
    let keep = |n: &GeoGraphNode| match &want {
        None => true,
        Some(w) => [&n.region_type, &n.poi_type, &n.route_type].iter().any(|t| t.as_deref().map_or(false, |t| t.to_lowercase().contains(w.as_str()))),
    };
    let key = |n: &GeoGraphNode| -> Option<String> {
        let ty = format!("{:?}", n.node_type);
        if let Some(name) = n.name.as_deref().filter(|x| !x.trim().is_empty()) { return Some(format!("{ty}|name|{}", name.trim())); }
        n.point.as_ref().map(|p| format!("{ty}|pt|{:.9}|{:.9}", p.lon, p.lat))
    };
    let index = |v: &[GeoGraphNode]| {
        let mut m: std::collections::BTreeMap<String, Vec<usize>> = std::collections::BTreeMap::new();
        let mut nokey = Vec::new();
        for (i, n) in v.iter().enumerate() { if !keep(n) { continue; } match key(n) { Some(k) => m.entry(k).or_default().push(i), None => nokey.push(n.node_id) } }
        (m, nokey)
    };
    let (bm, b_nokey) = index(before);
    let (am, a_nokey) = index(after);
    let (mut added, mut removed, mut changed, mut ambiguous) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (k, bi) in &bm {
        match am.get(k) {
            None => for &i in bi { removed.push(serde_json::json!({"node_id": before[i].node_id, "name": before[i].name, "type": format!("{:?}", before[i].node_type)})); },
            Some(ai) if ai.len() == 1 && bi.len() == 1 => {
                let (b, a) = (&before[bi[0]], &after[ai[0]]);
                let moved = match (node_pos(b), node_pos(a)) { (Some(p), Some(q)) => Some(haversine_distance_m(&p, &q)), _ => None };
                let d = |x: Option<f64>, y: Option<f64>| match (x, y) { (Some(x), Some(y)) => Some(y - x), _ => None };
                let (da, dl, de) = (d(b.area_km2, a.area_km2), d(b.length_m, a.length_m), d(b.elevation_m, a.elevation_m));
                if moved.map_or(false, |m| m > 0.0) || [da, dl, de].iter().any(|v| v.map_or(false, |v| v != 0.0)) {
                    changed.push(serde_json::json!({"before_node": b.node_id, "after_node": a.node_id, "name": a.name, "moved_m": moved, "area_km2_delta": da, "length_m_delta": dl, "elevation_m_delta": de}));
                }
            }
            Some(ai) => ambiguous.push(serde_json::json!({"identity": k, "before_nodes": bi.len(), "after_nodes": ai.len()})),
        }
    }
    for (k, ai) in &am { if !bm.contains_key(k) { for &i in ai { added.push(serde_json::json!({"node_id": after[i].node_id, "name": after[i].name, "type": format!("{:?}", after[i].node_type)})); } } }
    serde_json::json!({
        "filter": want, "added": added, "removed": removed, "changed": changed,
        "ambiguous_identity": ambiguous,
        "unmatched_no_identity": {"before": b_nokey, "after": a_nokey},
        "basis": "identity = (node type, name) when named, else exact coordinates; movement = haversine metres between points (or bounding-box centres); no nearest-neighbour guessing"
    })
}

/// Uniform grid index over node positions; cell size derived from the data (extent / ceil(sqrt(n)) per axis).
fn grid_index(nodes: &[GeoGraphNode]) -> serde_json::Value {
    let pts: Vec<(u64, GeoPoint)> = nodes.iter().filter_map(|n| node_pos(n).map(|p| (n.node_id, p))).collect();
    let unplaced: Vec<u64> = nodes.iter().filter(|n| node_pos(n).is_none()).map(|n| n.node_id).collect();
    if pts.is_empty() { return serde_json::json!({"cells": {}, "indexed": 0, "unplaced": unplaced, "basis": "no node has a point or bounding box"}); }
    let (mut lo0, mut la0, mut lo1, mut la1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (_, p) in &pts { lo0 = lo0.min(p.lon); la0 = la0.min(p.lat); lo1 = lo1.max(p.lon); la1 = la1.max(p.lat); }
    let side = (pts.len() as f64).sqrt().ceil().max(1.0);
    let (cw, ch) = (((lo1 - lo0) / side).max(f64::MIN_POSITIVE), ((la1 - la0) / side).max(f64::MIN_POSITIVE));
    let mut cells: std::collections::BTreeMap<String, Vec<u64>> = std::collections::BTreeMap::new();
    for (id, p) in &pts {
        let cx = (((p.lon - lo0) / cw).floor() as i64).min(side as i64 - 1);
        let cy = (((p.lat - la0) / ch).floor() as i64).min(side as i64 - 1);
        cells.entry(format!("{cx},{cy}")).or_default().push(*id);
    }
    serde_json::json!({
        "index_type": "Grid", "extent": {"min_lon": lo0, "min_lat": la0, "max_lon": lo1, "max_lat": la1},
        "cells_per_axis": side as u64, "cell_deg": {"lon": cw, "lat": ch}, "indexed": pts.len(), "unplaced": unplaced, "cells": cells,
        "basis": "cell = floor((coord - min) / cell size); cell size = extent / ceil(sqrt(n)) per axis (derived from the data)"
    })
}

pub fn haversine_distance_m(a: &GeoPoint, b: &GeoPoint) -> f64 {
    const R: f64 = 6_371_000.0; // Earth radius in meters
    let dlat = (b.lat - a.lat).to_radians();
    let dlon = (b.lon - a.lon).to_radians();
    let lat1 = a.lat.to_radians();
    let lat2 = b.lat.to_radians();
    let h = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * R * h.sqrt().asin()
}

/// Bearing from a to b in degrees (0 = North, clockwise)
pub fn bearing_deg(a: &GeoPoint, b: &GeoPoint) -> f64 {
    let dlon = (b.lon - a.lon).to_radians();
    let lat1 = a.lat.to_radians();
    let lat2 = b.lat.to_radians();
    let y = dlon.sin() * lat2.cos();
    let x = lat1.cos() * lat2.sin() - lat1.sin() * lat2.cos() * dlon.cos();
    (y.atan2(x).to_degrees() + 360.0) % 360.0
}

/// Polygon area (m²) — EDITED 2026-11-25: was a degrees² shoelace scaled by a mean-latitude factor (approximate); now the authalic-sphere area of geodesy.rs (WGS84 equal-area latitude).
pub fn polygon_area_m2(ring: &[GeoPoint]) -> f64 {
    geodesy::ring_area_m2(&ring.iter().map(|p| [p.lon, p.lat]).collect::<Vec<_>>()).abs()
}

/// Point-in-polygon test (ray casting, WGS84)
pub fn point_in_polygon(point: &GeoPoint, ring: &[GeoPoint]) -> bool {
    let mut inside = false;
    let n = ring.len();
    let mut j = n - 1;
    for i in 0..n {
        let xi = ring[i].lon; let yi = ring[i].lat;
        let xj = ring[j].lon; let yj = ring[j].lat;
        if ((yi > point.lat) != (yj > point.lat))
            && (point.lon < (xj - xi) * (point.lat - yi) / (yj - yi) + xi)
        { inside = !inside; }
        j = i;
    }
    inside
}

// ─────────────────────────────────────────────────────────────────────────────
// PIPELINE EXECUTOR
// ─────────────────────────────────────────────────────────────────────────────

/// 2026-12-25 (master prompt 0.14, W1.3e): `Clone`, so a builder that holds the executor by reference can still ask its nominations through the shared
/// `judge_nominations` (each vote needs a call that owns what it captures): the clone is an owned copy of two paths.
#[derive(Clone)]
struct PipelineExecutor { zsei_path: String, prompt_pipeline_path: String }

impl PipelineExecutor {
    fn new() -> Self {
        Self {
            zsei_path: env::var("OZONE_ZSEI_PATH").unwrap_or_else(|_| "./zsei_data".into()),
            prompt_pipeline_path: env::var("OZONE_PROMPT_PIPELINE_PATH").or_else(|_| env::var("OZONE_PROMPT_PIPELINE")).unwrap_or_else(|_| "./pipeline_9".into()),
        }
    }

    async fn llm_zero_shot(&self, prompt: &str, max_tokens: usize) -> Result<String, String> {
        let input = serde_json::json!({ "action": "Prompt","call_site":"geospatial:llm_zero_shot", "prompt": prompt, "max_tokens": max_tokens, "temperature": 0.05, "system_prompt": "Geospatial analysis. Return only valid JSON." });
        let result: Result<serde_json::Value, String> = std::process::Command::new(&self.prompt_pipeline_path)
            .arg("--input").arg(input.to_string())
            .output()
            .map_err(|e| e.to_string())
            .and_then(|out| serde_json::from_slice::<serde_json::Value>(&out.stdout).map_err(|e| e.to_string()));
        capture::capture_zero_shot_call("geospatial", "llm_zero_shot", prompt, &result);
        let r = result?;
        r["response"].as_str().filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).ok_or_else(|| "prompt pipeline returned no response (not substituting an empty object)".to_string())
    }

    // 2026-11-27 (G-EDIT fix, FULL_STATE_CAPTURE §1): ONE copy. Once the graph is REGISTERED (graphs/geospatial_<id>.json exists — persist writes it
    // under the container id the output returns) every save goes THERE, the file the host indexes and spans out over; before registration
    // (CreateGraph's intermediate saves under the local id) it goes to local/ as before. Durable replace (tmp + rename).
    fn save_graph(&self, g: &GeoGraph) -> Result<(), String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/geospatial_{}.json", g.graph_id));
        let path = if registered.exists() { registered } else { std::path::PathBuf::from(format!("{}/local/geo_graph_{}.json", self.zsei_path, g.graph_id)) };
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(g).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    // 2026-11-27 (G-EDIT fix): the REGISTERED graph (graphs/geospatial_<id>.json — the id CreateGraph returns) is read first; the legacy local/ copy
    // only when no registered file exists. A registered file that does not parse is an ERROR naming the file (never a silent fallback to a stale copy).
    fn load_graph(&self, id: u64) -> Result<GeoGraph, String> {
        let data_dir = std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string());
        let registered = std::path::Path::new(&data_dir).join(format!("graphs/geospatial_{}.json", id));
        if registered.exists() {
            let t = std::fs::read_to_string(&registered).map_err(|e| format!("{}: {e}", registered.display()))?;
            return serde_json::from_str(&t).map_err(|e| format!("{}: the registered graph does not match the graph schema: {e}", registered.display()));
        }
        let path = format!("{}/local/geo_graph_{}.json", self.zsei_path, id);
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| format!("no graph {} (neither {} nor {path}): {e}", id, registered.display()))?).map_err(|e| e.to_string())
    }

    fn generate_id(&self) -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 }
    fn now_iso8601(&self) -> String { format!("{}", self.generate_id()) }
    fn extract_json_array(raw: &str) -> String { llm_review::extract_reviewed(raw, '[', ']', "[]", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
    fn extract_json_object(raw: &str) -> String { llm_review::extract_reviewed(raw, '{', '}', "{}", env!("CARGO_PKG_NAME")) }   // 2026-11-27: unreadable replies are recorded for review (shared/llm_review.rs), never dropped silently
}

// ─────────────────────────────────────────────────────────────────────────────
// LLM-BASED ANALYSIS
// ─────────────────────────────────────────────────────────────────────────────

impl PipelineExecutor {
    async fn infer_geographic_relationships(&self, nodes: &[GeoGraphNode]) -> Vec<(u64, u64, GeoEdgeType, String)> {
        self.infer_geographic_relationships_validated(nodes).await.0
    }

    async fn infer_geographic_relationships_validated(&self, nodes: &[GeoGraphNode]) -> (Vec<(u64, u64, GeoEdgeType, String)>, semantic_relations::Validated) {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let (proposed, mut validated) = self.infer_geographic_relationships_validated_proposed(nodes).await;
        let describe = |id: &u64| nodes.iter().find(|n| n.node_id == *id).map(|n| format!("{:?}: {}", n.node_type, n.content));
        let (kept, refused) = crate::judge::vote_relations("geo:proposed_relation", proposed, describe, |p: String| async move { self.llm_zero_shot(&p, 20).await }).await;
        validated.accepted.retain(|a| kept.iter().any(|k| k.0.to_string() == a.from && k.1.to_string() == a.to));
        validated.rejected.extend(refused.into_iter().map(|(raw, reason)| semantic_relations::RejectedRelation { raw, reason }));
        (kept, validated)
    }

    async fn infer_geographic_relationships_validated_proposed(&self, nodes: &[GeoGraphNode]) -> (Vec<(u64, u64, GeoEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }
        // 2026-11-27: was `.take(25)` (a silent cut) → every PAIR of 12-node batches. E9 (2026-12-01): the batch size now comes from the READING
        // window (shared/window_batch.rs all_pairs_plan: k = half of one call's fit) and the plan is NON-recursive (each prompt goes to the
        // single-call `_one`, so a re-split can never loop). Every node pair still appears in some prompt; edges merged, records concatenated.
        let sizes: Vec<usize> = nodes.iter().map(|n| n.content.len() + n.name.as_deref().map(|x| x.len()).unwrap_or(0) + 200).collect();
        // 2026-12-05 (register step 0): each prompt now fits the reading window INCLUDING its reply — the plan keeps the reserve every
        // relation call derives from the window (a quarter of it, never under 2,500) free for the answer, and charges the real scaffold
        // (both were a fixed 700 + 1024 before, whatever the model's window).
        let plan = window_batch::all_pairs_plan(&sizes, &Self::geographic_relationship_prompt(""), semantic_relations::call_reserve_tokens());
        if plan.len() <= 1 { return self.infer_geographic_relationships_one(nodes).await; }
        let (mut out, mut val): (Vec<(u64, u64, GeoEdgeType, String)>, semantic_relations::Validated) = (Vec::new(), semantic_relations::Validated::default());
        for prompt_ranges in plan {
            let combined: Vec<GeoGraphNode> = prompt_ranges.into_iter().flat_map(|r| nodes[r].iter().cloned()).collect();
            let (e, v) = self.infer_geographic_relationships_one(&combined).await;
            for r in e { if !out.iter().any(|o| o.0 == r.0 && o.1 == r.1 && std::mem::discriminant(&o.2) == std::mem::discriminant(&r.2)) { out.push(r); } }
            val.accepted.extend(v.accepted); val.rejected.extend(v.rejected);
        }
        (out, val)
    }

    async fn infer_geographic_relationships_one(&self, nodes: &[GeoGraphNode]) -> (Vec<(u64, u64, GeoEdgeType, String)>, semantic_relations::Validated) {
        if nodes.len() < 2 { return (vec![], semantic_relations::Validated::default()); }

        let node_list: Vec<serde_json::Value> = nodes.iter().map(|n| serde_json::json!({
            "node_id": n.node_id, "type": format!("{:?}", n.node_type),
            "content": n.content, // E9 2026-12-01: full content (all-pairs batches are sized by it; was cut at 80 chars)
            "name": n.name,
            "region_type": n.region_type,
            "route_type": n.route_type,
            "lat": n.point.as_ref().map(|p| p.lat),
            "lon": n.point.as_ref().map(|p| p.lon),
        })).collect();

        let prompt = Self::geographic_relationship_prompt(&serde_json::to_string_pretty(&node_list).unwrap_or_default());
        // the reply budget every relation call derives from the reading window (shared/semantic_relations.rs) — the plan kept this much free.
        // A reply that does not parse, or a call that fails, is asked once more; if it is still not an answer the prompt was NOT judged: said
        // here and kept as a rejected record (it travels with the graph's rejections), never "no relations".
        let mut last_error = String::new();
        for _ in 0..2 {
            match self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await {
                Ok(raw) => {
                    let json_str = Self::extract_json_array(&raw);
                    match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        Ok(items) => {
                            let proposal = serde_json::json!({"relations": items.iter().map(|v| serde_json::json!({
                                "from": v["from_node_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
                                "to": v["to_node_id"].as_u64().map(|x| x.to_string()).unwrap_or_default(),
                                "relation": v["relation"].as_str().unwrap_or(""),
                                "evidence": v["evidence"].as_str().unwrap_or(""),
                            })).collect::<Vec<_>>()});
                            let entities: Vec<String> = node_list.iter().map(|v| v["node_id"].to_string()).collect();
                            let source: String = node_list.iter()
                                .map(|v| format!("{} {} {}", v["node_id"], v["name"].as_str().unwrap_or(""), v["content"].as_str().unwrap_or("")))
                                .collect::<Vec<_>>().join("\n");
                            let validated = semantic_relations::validate_mapped(&proposal, &entities, &source);
                            // Edges come only from the validated accepted set. A raw proposal
                            // the validator rejected stays in zero_shot_rejected, not an edge.
                            let accepted: std::collections::HashSet<(String, String, String)> = validated.accepted.iter()
                                .map(|a| (a.from.clone(), a.to.clone(), a.domain_relation.clone().unwrap_or_else(|| a.relation.clone())))
                                .collect();
                            let legacy: Vec<(u64, u64, GeoEdgeType, String)> = items.iter().filter_map(|v| {
                                let from = v["from_node_id"].as_u64()?;
                                let to = v["to_node_id"].as_u64()?;
                                let label = v["relation"].as_str().unwrap_or("").trim().to_string();
                                if !accepted.contains(&(from.to_string(), to.to_string(), label)) { return None; }
                                let etype = map_geo_edge_str(v["edge_type"].as_str().unwrap_or("Affects"));
                                let reason = v["reason"].as_str().unwrap_or("").to_string();
                                Some((from, to, etype, reason))
                            }).collect();
                            return (legacy, validated);
                        }
                        Err(e) => last_error = format!("the reply does not parse: {e}"),
                    }
                }
                Err(e) => last_error = format!("the call failed: {e}"),
            }
        }
        eprintln!("infer_geographic_relationships: the {} nodes of one prompt were NOT judged (asked twice): {}", nodes.len(), last_error);
        (vec![], semantic_relations::Validated {
            accepted: Vec::new(),
            rejected: vec![semantic_relations::RejectedRelation {
                raw: String::new(),
                reason: format!("the {} nodes of one all-pairs prompt were NOT judged (asked twice): {}", nodes.len(), last_error),
            }],
        })
    }

    /// The relationship prompt over a node list. `""` gives the prompt with no nodes — its scaffold, which the batch plan charges.
    fn geographic_relationship_prompt(list_json: &str) -> String {
        format!(r#"
Identify geographic relationships between these geospatial features.

Nodes: {list_json}

Available types: LocatedIn, Borders, Adjacent, ConnectsTo, RoutesThrough, ContainsPOI,
ServedBy, AdministrativePartOf, NeighborOf, VisibleFrom, OnRoute, Affects,
CausedBy, DerivedFrom, TemporalPrecedes, SimilarTo

Also give each item "relation" (one of: {}) and "evidence" (a phrase copied exactly from the name or content of one of the two nodes).

Return ONLY valid JSON array:
[{{"from_node_id": N, "to_node_id": M, "edge_type": "TypeName", "reason": "brief", "relation": "RelationName", "evidence": "exact phrase"}}]"#,
            semantic_relations::ZSEI_RELATIONS.join(", "))
    }

    async fn classify_region_types_llm(&self, regions: &[GeoRegion]) -> Vec<(u64, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.classify_region_types_llm_proposed(regions).await;
        crate::judge::vote_labels("geo:region_type", proposed, |x| crate::judge::evidence_for(regions, "region_id", x.0).map(|e| (e, x.1.clone())), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn classify_region_types_llm_proposed(&self, regions: &[GeoRegion]) -> Vec<(u64, String)> {
        if regions.is_empty() { return vec![]; }
        // 2026-11-27: was `.take(20)` — items past 20 were NEVER sent (a silent cut). Now BATCHES of 20 (a prompt size, not a cap): every item is processed.
        let list: Vec<serde_json::Value> = regions.iter().map(|r| serde_json::json!({
            "region_id": r.region_id, "name": r.name, "area_km2": r.area_km2,
            "admin_level": r.admin_level, "properties": r.properties,
        })).collect();
        // E9 (2026-12-01): batch size = the READING window's fit of these prompt items (shared/window_batch.rs), not a fixed 20 (each item
        // is classified on its own, so batches are safe; split and recursed in order — every item is sent).
        // one answer of the shape the prompt requests (12 tokens by the shared estimator on a representative row), plus half as much again
        let reply_item_tokens: usize = 24;
        // the prompt with no items in it is what each batch is charged for; the same text renders every batch
        let render = |list_json: &str| format!(r#"
Classify each geographic region type:
Country, State, Province, County, City, District, Neighborhood, Parcel,
LandUse, ZoningArea, WatershedBasin, NaturalArea, ProtectedArea, MilitaryZone,
MaritimeZone, AirspaceZone, CoverageZone

Regions: {list_json}
Return ONLY valid JSON array: [{{"region_id": N, "region_type": "TypeName"}}]"#);
        // the batch fits the READING window INCLUDING its answers (shared/window_batch.rs); split and recursed in order — every item is sent
        let fit = window_batch::first_batch_len_with_reply(&list, &render(""), reply_item_tokens, |v| v.to_string());
        if fit < regions.len() { let mut out = Box::pin(self.classify_region_types_llm_proposed(&regions[..fit])).await; out.extend(Box::pin(self.classify_region_types_llm_proposed(&regions[fit..])).await); return out; }

        let prompt = render(&serde_json::to_string_pretty(&list).unwrap_or_default());
        match self.llm_zero_shot(&prompt, window_batch::reply_budget_tokens(list.len(), reply_item_tokens)).await {
            Ok(raw) => {
                let json_str = Self::extract_json_array(&raw);
                (match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
                        // an answer for this batch: it parses and names something
                        Ok(rows) if !rows.is_empty() || regions.len() == 1 => rows,
                        // otherwise (a reply that does not parse, or names nothing) the attempt is captured under this site's name and the batch is
                        // split and asked again, down to one item — never an empty answer for many items
                        _ if regions.len() > 1 => {
                            let mid = regions.len() / 2;
                            let mut both = Box::pin(self.classify_region_types_llm_proposed(&regions[..mid])).await;
                            both.extend(Box::pin(self.classify_region_types_llm_proposed(&regions[mid..])).await);
                            return both;
                        }
                        _ => Vec::new(),
                }).into_iter()
                    .filter_map(|v| Some((v["region_id"].as_u64()?, v["region_type"].as_str()?.to_string())))
                    .collect()
            }
            Err(_) => vec![],
        }
    }

    /// 2026-12-01 (E9 + doctrines): WAS the first 2000 chars of the text (the rest never read — a cut) and "best-guess coordinates" from the
    /// model (invented positions). NOW the whole text is read in spans of whole lines sized to the READING window (shared/window_batch.rs);
    /// references are merged by (name, type); coordinates are NOT asked of the model (None) — positions come from a geocoder tool (a missing
    /// tool, recorded in the register), never a guess. Called by the `ExtractPlaceReferences` action (2026-12-01).
    /// 2026-12-05 (register step 0): each span fits the reading window INCLUDING its reply — the reserve every relation call derives from the
    /// window is kept free for the answer (it was a fixed 400 + 1024 before), and the call sends that derived budget. A reply that does not
    /// parse for a span of several lines is not an answer: the attempt is captured under this site's name and the span is split and asked
    /// again, down to one line.
    async fn extract_place_references_from_text_llm(&self, text: &str) -> Vec<(String, String, Option<f64>, Option<f64>)> {
        let lines: Vec<&str> = text.lines().collect();
        let mut out: Vec<(String, String, Option<f64>, Option<f64>)> = Vec::new();
        let scaffold = Self::place_references_prompt("");
        for r in window_batch::batches(&lines, &scaffold, semantic_relations::call_reserve_tokens(), |l| l.to_string()) {
            for (name, ptype) in self.extract_place_references_from_lines(&lines[r]).await {
                if !out.iter().any(|o| o.0 == name && o.1 == ptype) { out.push((name, ptype, None, None)); }
            }
        }
        out
    }

    /// The place references of one span of whole lines. An empty list is a real answer (a span may hold no reference); a reply that does
    /// not parse is not — for several lines the span is split and asked again.
    async fn extract_place_references_from_lines(&self, lines: &[&str]) -> Vec<(String, String)> {
        // NOMINATION -> JUDGE (2026-12-16): the model proposes (`_proposed`), a strength-N yes/no decides; a NO leaves it unset.
        let proposed = self.extract_place_references_from_lines_proposed(lines).await;
        let span = lines.join("\n").to_lowercase();
        // a place the text does not contain is dropped without a vote; one it does contain is put to the vote
        let present: Vec<(String, String)> = proposed.into_iter().filter(|(name, _)| !name.trim().is_empty() && span.contains(&name.to_lowercase())).collect();
        let text = lines.join("\n");
        crate::judge::vote_labels("geo:place_reference", present, |x| Some((text.clone(), format!("\"{}\" names a place of type {}", x.0, x.1))), |p: String| async move { self.llm_zero_shot(&p, 20).await }).await
    }

    async fn extract_place_references_from_lines_proposed(&self, lines: &[&str]) -> Vec<(String, String)> {
        let span = lines.join("\n");
        if span.trim().is_empty() { return vec![]; }
        let prompt = Self::place_references_prompt(&span);
        let Ok(raw) = self.llm_zero_shot(&prompt, semantic_relations::reply_budget_tokens()).await else { return vec![] };
        let json_str = Self::extract_json_array(&raw);
        let rows = match serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
            Ok(rows) => rows,
            Err(_) if lines.len() > 1 => {
                let mid = lines.len() / 2;
                let mut both = Box::pin(self.extract_place_references_from_lines_proposed(&lines[..mid])).await;
                both.extend(Box::pin(self.extract_place_references_from_lines_proposed(&lines[mid..])).await);
                return both;
            }
            Err(_) => Vec::new(),
        };
        rows.into_iter().filter_map(|v| {
            let name = v["name"].as_str().map(|x| x.trim().to_string()).filter(|x| !x.is_empty())?;
            let ptype = v["type"].as_str().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).unwrap_or_else(|| "untyped".to_string());
            Some((name, ptype))
        }).collect()
    }

    /// The extraction prompt over a span of text. `""` gives the prompt with no text — its scaffold, which the span plan charges.
    fn place_references_prompt(text: &str) -> String {
        format!(r#"
Extract all geographic place references from this text.
For each reference: name and type (city/country/region/address/landmark/etc.). Do not give coordinates.

Text: {text}

Return ONLY valid JSON array:
[{{"name": "...", "type": "..."}}]"#)
    }

    /// Dijkstra shortest path (simplified, works on geo graph node centroids)
    fn dijkstra_shortest_path(
        nodes: &[GeoGraphNode],
        edges: &[GeoGraphEdge],
        from_node_id: u64,
        to_node_id: u64,
    ) -> Option<Vec<u64>> {
        use std::collections::BinaryHeap;
        use std::cmp::Ordering;

        #[derive(Eq, PartialEq)]
        struct State { cost: u64, node: u64 }

        impl Ord for State {
            fn cmp(&self, other: &Self) -> Ordering { other.cost.cmp(&self.cost) }
        }
        impl PartialOrd for State {
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) }
        }

        let valid_ids: std::collections::HashSet<u64> = nodes.iter().map(|n| n.node_id).collect();
        if !valid_ids.contains(&from_node_id) || !valid_ids.contains(&to_node_id) { return None; }

        let mut dist: HashMap<u64, u64> = HashMap::new();
        let mut prev: HashMap<u64, u64> = HashMap::new();
        let mut heap = BinaryHeap::new();

        dist.insert(from_node_id, 0);
        heap.push(State { cost: 0, node: from_node_id });

        while let Some(State { cost, node }) = heap.pop() {
            if node == to_node_id {
                let mut path = vec![to_node_id];
                let mut current = to_node_id;
                while let Some(&p) = prev.get(&current) {
                    path.push(p);
                    current = p;
                }
                path.reverse();
                return Some(path);
            }
            if cost > *dist.get(&node).unwrap_or(&u64::MAX) { continue; }

            // 2026-12-25 (master prompt 0.14, W1.3e): the search walked EVERY edge type as if it were a road (a `Contains`, a `NearTo`, a `Within`), so a "route" could pass
            // through the scene root or hop between places that are merely near each other. Only `ConnectsTo` edges are links a route can follow.
            for edge in edges.iter().filter(|e| matches!(e.edge_type, GeoEdgeType::ConnectsTo) && (e.from_node == node || e.to_node == node)) {
                let next = if edge.from_node == node { edge.to_node } else { edge.from_node };
                if !valid_ids.contains(&next) { continue; }
                // Compute edge cost from haversine distance
                let from_node = nodes.iter().find(|n| n.node_id == node);
                let to_node_geo = nodes.iter().find(|n| n.node_id == next);
                let edge_cost = match (from_node.and_then(|n| n.point.as_ref()), to_node_geo.and_then(|n| n.point.as_ref())) {
                    (Some(a), Some(b)) => (haversine_distance_m(a, b) * 1000.0) as u64, // mm precision
                    _ => (1.0 / edge.weight.max(0.001) * 1000.0) as u64,
                };
                let next_cost = cost.saturating_add(edge_cost);
                if next_cost < *dist.get(&next).unwrap_or(&u64::MAX) {
                    dist.insert(next, next_cost);
                    prev.insert(next, node);
                    heap.push(State { cost: next_cost, node: next });
                }
            }
        }
        None
    }
}

fn map_geo_edge_str(s: &str) -> GeoEdgeType {
    match s {
        "LocatedAt"              => GeoEdgeType::LocatedAt,
        "LocatedIn"              => GeoEdgeType::LocatedIn,
        "Borders"                => GeoEdgeType::Borders,
        "Overlaps"               => GeoEdgeType::Overlaps,
        "Intersects"             => GeoEdgeType::Intersects,
        "Adjacent"               => GeoEdgeType::Adjacent,
        "ConnectsTo"             => GeoEdgeType::ConnectsTo,
        "RoutesThrough"          => GeoEdgeType::RoutesThrough,
        "ElevationAffects"       => GeoEdgeType::ElevationAffects,
        "ContainsPOI"            => GeoEdgeType::ContainsPOI,
        "ServedBy"               => GeoEdgeType::ServedBy,
        "TrajectoryPassesThrough"=> GeoEdgeType::TrajectoryPassesThrough,
        "VisibleFrom"            => GeoEdgeType::VisibleFrom,
        "WithinFloodZone"        => GeoEdgeType::WithinFloodZone,
        "AdministrativePartOf"   => GeoEdgeType::AdministrativePartOf,
        "NeighborOf"             => GeoEdgeType::NeighborOf,
        "OnRoute"                => GeoEdgeType::OnRoute,
        "DescribedByText"        => GeoEdgeType::DescribedByText,
        "Anchors3DScene"         => GeoEdgeType::Anchors3DScene,
        "OverlaysRadarCoverage"  => GeoEdgeType::OverlaysRadarCoverage,
        "NavigationAreaFor"      => GeoEdgeType::NavigationAreaFor,
        "Affects"                => GeoEdgeType::Affects,
        "CausedBy"               => GeoEdgeType::CausedBy,
        "Enables"                => GeoEdgeType::Enables,
        "TemporalPrecedes"       => GeoEdgeType::TemporalPrecedes,
        "DerivedFrom"            => GeoEdgeType::DerivedFrom,
        "PartOf"                 => GeoEdgeType::PartOf,
        "SimilarTo"              => GeoEdgeType::SimilarTo,
        _                        => GeoEdgeType::Affects,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// GRAPH CREATION
// ─────────────────────────────────────────────────────────────────────────────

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
async fn persist_geo_graph(graph: &mut GeoGraph) -> Result<(), String> {
    let keywords: Vec<String> = {
        let mut k: Vec<String> = graph.nodes.iter()
            .flat_map(|n| n.keywords.iter().cloned())
            .collect();
        k.sort(); k.dedup();
        if k.is_empty() { k.push("geospatial".to_string()); }
        // container keyword set kept WHOLE (no 12-keyword cut — doctrine audit #33, 2026-11-04)
        k
    };
    let name = format!("Geospatial graph ({} nodes, {} edges)", graph.nodes.len(), graph.edges.len());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let container = serde_json::json!({
        "global_state": {"container_id": 0, "parent_id": graph.project_id, "child_ids": [], "child_count": 0, "version": 1},
        "local_state": {
            "metadata": {"container_type": "ModalityGraph", "modality": "Geospatial", "created_at": now,
                "updated_at": now, "provenance": "geospatial-pipeline", "permissions": 0, "owner_id": 0,
                "name": name, "materialized_path": null},
            "context": {"categories": [], "methodologies": [], "keywords": keywords,
                "topics": ["geospatial"], "relationships": [], "learned_associations": [], "embedding": null},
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
    let rel = format!("graphs/geospatial_{}.json", new_id);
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

/// 2026-12-18 (master prompt 0.13 B): the entry the place-geocoding action (`GeocodeReferences`) uses. The graph it makes had never a judged pass (the judge was never asked
/// for it). The creation is now kept beside the graph as the `CreateGraph` input of the same analysis, so the host's enrichment worker asks for that pass.
async fn create_graph(executor: &PipelineExecutor, analysis: GeoAnalysisResult, project_id: u64) -> GeoModalityOutput {
    let kept = serde_json::to_value(&analysis).ok().map(|analysis| serde_json::json!({ "type": "CreateGraph", "analysis": analysis, "project_id": project_id, "judge": false }));
    let out = create_graph_into(executor, analysis, project_id, SpatialParams::default(), false, None).await;
    if let (true, Some(kept), Some(graph_id)) = (out.success, kept, out.graph_id) {
        if let Some(e) = graph_enrich::keep_pending("geospatial", graph_id, &kept) {
            eprintln!("graph_enrich: {e}; the judged pass stays owed");
        }
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B, extended to every judged pipeline): `CreateGraph` in two passes. With the judge off this entry builds the STRUCTURAL graph (no model
/// call) and keeps the creation's own input beside the graph, so the host's enrichment worker can ask for the judged pass (`EnrichGraph`). With the judge on nothing changes.
async fn create_graph_with(executor: &PipelineExecutor, analysis: GeoAnalysisResult, project_id: u64, params: SpatialParams, run_judge: bool) -> GeoModalityOutput {
    let mut out = create_graph_into(executor, analysis, project_id, params, run_judge, None).await;
    if let Some(e) = graph_enrich::after_creation("geospatial", out.success, out.graph_id, run_judge) {
        out.save_error = Some(match out.save_error.take() { Some(s) => format!("{s}; {e}"), None => e });
    }
    out
}

/// 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. It reads the input the structural creation kept, runs this crate's own build with the judge on
/// (nothing committed on the way), and `graph_enrich::finish` merges the rebuilt graph into the stored one under the same id. A vote that cannot be obtained is asked again
/// by the vote core and is never read as a NO. The kept input leaves only when the pass was written.
async fn enrich_graph(executor: &PipelineExecutor, graph_id: u64, judge: bool) -> Result<GeoModalityOutput, String> {
    let pending = graph_enrich::read_pending("geospatial", graph_id)?;
    if !judge {
        return Ok(GeoModalityOutput { success: true, graph_id: Some(graph_id), ..Default::default() });
    }
    let GeoModalityAction::CreateGraph { analysis, project_id, spatial, .. } = serde_json::from_value::<GeoModalityAction>(pending["input"].clone())
        .map_err(|e| format!("the input kept for graph {graph_id} does not read back as a GeoModalityAction CreateGraph: {e}"))?
    else {
        return Err(format!("the input kept for graph {graph_id} is not a CreateGraph"));
    };
    graph_enrich::set_replaying(true);
    let out = create_graph_into(executor, analysis, project_id, spatial.unwrap_or_default(), true, Some(graph_id)).await;
    graph_enrich::set_replaying(false);
    if out.success {
        if let Err(e) = graph_enrich::drop_pending("geospatial", graph_id) {
            eprintln!("graph_enrich: {e}");
        }
    }
    Ok(out)
}

async fn create_graph_into(executor: &PipelineExecutor, analysis: GeoAnalysisResult, project_id: u64, params: SpatialParams, run_judge: bool, into_graph_id: Option<u64>) -> GeoModalityOutput {
    // 2026-12-16 (tools/wire_unknown_fills.py): a type the supplier left Unknown is JUDGED, not left blank: the record's stated fields are the evidence, one declared value is picked and voted; no pick leaves it Unknown (review store).
    // 2026-12-19 (master prompt 0.13 B): a type the source did not state is judged in the judged pass. In the structural pass it waits for that pass; only a judged build
    // that got no label says "not stated".
    fn shown_type<T: std::fmt::Debug>(v: &T, judged: bool) -> String {
        if judged || not_stated::is_stated(v) { not_stated::shown(v) } else { graph_enrich::PENDING_LABEL.to_string() }
    }
    let mut analysis = analysis;
    if run_judge {
        let _ = judge::fill_unknown_field("geospatial:location_type_fill", &mut analysis.locations, "location_type", &["Building", "Intersection", "POI", "Airport", "Port", "RailStation", "BusStop", "Hospital", "School", "Government", "Emergency", "Industrial", "Residential", "Park", "Forest", "Beach", "Mountain", "Lake", "River", "Antenna", "Tower", "Sensor", "Vehicle", "Person", "Asset"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("geospatial:region_type_fill", &mut analysis.regions, "region_type", &["Country", "State", "Province", "County", "City", "District", "Neighborhood", "Parcel", "LandUse", "ZoningArea", "WatershedBasin", "NaturalArea", "ProtectedArea", "MilitaryZone", "MaritimeZone", "AirspaceZone", "CoverageZone"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("geospatial:route_type_fill", &mut analysis.routes, "route_type", &["Road", "Path", "Footway", "Cycleway", "Rail", "Waterway", "AirCorridor", "Pipeline", "PowerLine"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("geospatial:boundary_type_fill", &mut analysis.boundaries, "boundary_type", &["Administrative", "Natural", "Coastline", "WaterBody", "ZoningBoundary", "PropertyLine"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
        let _ = judge::fill_unknown_field("geospatial:zone_type_fill", &mut analysis.flood_zones, "zone_type", &["AEZ_100yr", "AEZ_500yr", "Floodway", "Coastal", "RiverFloodplain"], |p: String| async move { executor.llm_zero_shot(&p, 20).await }).await;
    }

    // 2026-12-03: lists no typed node is built for yet: each supplied item is kept in the graph as a SuppliedRecord node
    supplied_records::typed(&[("boundaries", "BoundaryNode"), ("raster_layers", "RasterLayerNode")]);
    let supplied = supplied_records::records(&analysis, &["netcdf", "acquisition_date", "boundaries", "connectivity_graph", "data_sources", "raster_layers", "feature_count", "processing_notes"]);
    // 2026-12-19: the judged pass builds under the creation's own id (graph_enrich::build_id), so every node id and path it makes are the creation's own
    let graph_id = graph_enrich::build_id(executor.generate_id());
    let now = executor.now_iso8601();
    let mut nodes: Vec<GeoGraphNode> = Vec::new();
    let mut edges: Vec<GeoGraphEdge> = Vec::new();
    let mut node_id: u64 = 1;
    let mut edge_id: u64 = 1;
    // 2026-12-25 (master prompt 0.14, W1.3e): what a RULE derives in this builder and no judge saw. Each is asked at its own site with its context; the edge stays whatever the
    // verdict, which is written on it. The structural pass marks each as waiting.
    let mut edge_nominations: Vec<judge::Nomination> = Vec::new();
    let mut node_nominations: Vec<judge::Nomination> = Vec::new();

    // ── ROOT ──
    let root_id = node_id;
    nodes.push(GeoGraphNode {
        node_id: root_id, node_type: GeoNodeType::GeoScene,
        content: format!("GeoScene: {} locs {} regions {} routes {} pois {} trajectories crs={}",
            analysis.locations.len(), analysis.regions.len(), analysis.routes.len(),
            analysis.pois.len(), analysis.trajectories.len(), analysis.crs),
        bounding_box: Some(analysis.bounding_box.clone()),
        materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}", project_id, graph_id)),
        provisional: false, provisional_status: ProvisionalStatus::Finalized, version: 1,
        version_notes: vec![VersionNote { version: 1, note: "Initial creation".into(), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }],
        keywords: vec!["geospatial".into(), "map".into(), analysis.crs.clone()],
        hotness_score: 0.0, ..Default::default()
    });
    node_id += 1;

    // ── REGIONS ──
    // 2026-12-18 (master prompt 0.13 B): region types are model labels; the structural pass asks for none (each region then keeps the type the source states)
    let region_type_classifications = if run_judge { executor.classify_region_types_llm(&analysis.regions).await } else { Vec::new() };
    let region_type_map: HashMap<u64, String> = region_type_classifications.into_iter().collect();

    let region_node_ids: Vec<(u64, u64)> = analysis.regions.iter().map(|r| {
        // 2026-12-16: the voted type, else the type the source states, else ABSENT (it used to be the word "Unknown")
        let rtype: Option<String> = region_type_map.get(&r.region_id).cloned().or_else(|| if not_stated::is_stated(&r.region_type) { Some(format!("{:?}", r.region_type)) } else { None });
        let rid = node_id;
        nodes.push(GeoGraphNode {
            node_id: rid, node_type: GeoNodeType::RegionNode,
            content: format!("Region [{}]: {} area={:.2}km² pop={:?}",
                r.name.as_deref().unwrap_or("unnamed"), rtype.as_deref().unwrap_or(if run_judge { "type not stated" } else { graph_enrich::PENDING_LABEL }), r.area_km2, r.population),
            bounding_box: Some(GeoBoundingBox {
                min_lon: r.polygon.exterior.iter().map(|p| p.lon).fold(f64::INFINITY, f64::min),
                min_lat: r.polygon.exterior.iter().map(|p| p.lat).fold(f64::INFINITY, f64::min),
                max_lon: r.polygon.exterior.iter().map(|p| p.lon).fold(f64::NEG_INFINITY, f64::max),
                max_lat: r.polygon.exterior.iter().map(|p| p.lat).fold(f64::NEG_INFINITY, f64::max),
                ..Default::default()
            }),
            area_km2: Some(r.area_km2),
            region_type: rtype.clone(),
            admin_level: r.admin_level,
            name: r.name.clone(),
            point: Some(r.polygon.centroid.clone()),
            materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Region/{}", project_id, graph_id, r.region_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw: Vec<String> = vec!["region".into()]; if let Some(t) = &rtype { kw.push(t.to_lowercase()); } if let Some(ref name) = r.name { kw.push(name.to_lowercase()); } kw },
            hotness_score: 0.0,
            embedding_hint: Some(format!("geographic region:{} type: {}", r.name.as_deref().filter(|n| !not_stated::is_unknown_label(n)).map(|n| format!(" {n}")).unwrap_or_default(), rtype.as_deref().unwrap_or(if run_judge { "not stated" } else { graph_enrich::PENDING_LABEL }))),   // 2026-12-16: an unnamed region is not named "unknown"
            // 2026-11-27: the FULL polygon (exterior + holes, GeoJSON) is kept on the node — the graph used to keep only a bbox + centroid (geometry stripped)
            attributes: HashMap::from([("geometry".to_string(), serde_json::json!({"type": "Polygon", "coordinates": std::iter::once(&r.polygon.exterior).chain(r.polygon.holes.iter()).map(|ring| ring.iter().map(|p| vec![p.lon, p.lat]).collect::<Vec<_>>()).collect::<Vec<_>>()}))]),
            ..Default::default()
        });
        edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: rid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
        (r.region_id, rid)
    }).collect();

    // MULTI-PART FEATURES (2026-12-17, call-site row 164): one node per source feature with several polygons, owning its parts. A value the source states for the whole feature (population) is stated here.
    {
        let mut features: std::collections::BTreeMap<String, Vec<usize>> = std::collections::BTreeMap::new();
        for (i, r) in analysis.regions.iter().enumerate() {
            if let Some(key) = r.properties.get("ozone:feature").and_then(|v| v.as_str()) { features.entry(key.to_string()).or_default().push(i); }
        }
        for (key, members) in features {
            let parts: Vec<&GeoRegion> = members.iter().map(|&i| &analysis.regions[i]).collect();
            let name = parts.iter().find_map(|r| r.name.clone());
            let area: f64 = parts.iter().map(|r| r.area_km2).sum();
            let population = parts.iter().find_map(|r| r.population);
            let fid = node_id;
            nodes.push(GeoGraphNode { node_id: fid, node_type: GeoNodeType::FeatureNode,
                content: format!("Feature [{}]: {} parts, area={:.2}km²{}", name.as_deref().unwrap_or("unnamed"), parts.len(), area, population.map(|p| format!(", population {p} (stated for the whole feature)")).unwrap_or_default()),
                name: name.clone(), area_km2: Some(area),
                materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Feature/{}", project_id, graph_id, key)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: { let mut kw = vec!["feature".to_string()]; if let Some(n) = &name { kw.push(n.to_lowercase()); } kw }, hotness_score: 0.0, ..Default::default() });
            edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: fid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1; node_id += 1;
            for &m in &members { if let Some(&(_, rn)) = region_node_ids.get(m) { edges.push(GeoGraphEdge { edge_id, from_node: rn, to_node: fid, edge_type: GeoEdgeType::PartOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1; } }
        }
    }

    // TOPOLOGY (2026-12-15; it was one loose record): a summary node with the counts, and one node per connected group of neighbouring regions (a continent, an island group)
    // holding its member regions, grouped from the neighbour pairs the file's boundaries state
    if let Some(topo) = analysis.topology.as_ref() {
        let tid = node_id;
        nodes.push(GeoGraphNode { node_id: tid, node_type: GeoNodeType::TopologyNode,
            content: format!("Topology: {} regions, {} neighbour pairs, {} connected groups, cycles {}", topo.node_count, topo.edge_count, topo.connected_components, topo.has_cycles),
            materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Topology", project_id, graph_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["topology".into()], hotness_score: 0.0, ..Default::default() });
        edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: tid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
        let ids: Vec<u64> = region_node_ids.iter().map(|(id, _)| *id).collect();
        let mut parent: Vec<usize> = (0..ids.len()).collect();
        fn root_of(p: &mut Vec<usize>, x: usize) -> usize { if p[x] != x { let r = root_of(p, p[x]); p[x] = r; } p[x] }
        for (a, b) in &topo.adjacent {
            if let (Some(i), Some(j)) = (ids.iter().position(|x| x == a), ids.iter().position(|x| x == b)) { let (ra, rb) = (root_of(&mut parent, i), root_of(&mut parent, j)); parent[ra] = rb; }
        }
        let mut groups: std::collections::BTreeMap<usize, Vec<usize>> = std::collections::BTreeMap::new();
        for i in 0..ids.len() { let r = root_of(&mut parent, i); groups.entry(r).or_default().push(i); }
        for (k, members) in groups.values().filter(|m| m.len() > 1).enumerate() {
            let gid = node_id;
            nodes.push(GeoGraphNode { node_id: gid, node_type: GeoNodeType::TopologyNode,
                content: format!("Connected group {}: {} neighbouring regions", k + 1, members.len()),
                materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Topology/Group/{}", project_id, graph_id, k + 1)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["topology".into(), "group".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(GeoGraphEdge { edge_id, from_node: tid, to_node: gid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1; node_id += 1;
            for &m in members { if let Some(&(_, rn)) = region_node_ids.get(m) { edges.push(GeoGraphEdge { edge_id, from_node: rn, to_node: gid, edge_type: GeoEdgeType::PartOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1; } }
        }
    }

    // Administrative hierarchy (inner regions inside outer)
    for i in 0..analysis.regions.len() {
        for j in 0..analysis.regions.len() {
            if i == j { continue; }
            let ri = &analysis.regions[i];
            let rj = &analysis.regions[j];
            if let Some(nid_i) = region_node_ids.iter().find(|(id, _)| *id == ri.region_id).map(|(_, nid)| *nid) {
                if let Some(nid_j) = region_node_ids.iter().find(|(id, _)| *id == rj.region_id).map(|(_, nid)| *nid) {
                    // If rj admin level > ri, rj is inside ri (higher admin_level = smaller unit)
                    if let (Some(al_i), Some(al_j)) = (ri.admin_level, rj.admin_level) {
                        if al_j > al_i && point_in_polygon(&rj.polygon.centroid, &ri.polygon.exterior) {
                            // 2026-12-25 (W1.3e): "a deeper admin level, and the centroid inside the other's outline" is a rule's nomination (an enclave's centroid lies inside the
                            // country around it too). Asked in the judged pass with both regions named; the edge stays whatever the verdict.
                            let mut properties = HashMap::new();
                            properties.insert("basis".to_string(), serde_json::json!("the inner region's admin level is deeper and its centroid lies inside the outer region's outline"));
                            if !run_judge { properties.insert("judged".to_string(), serde_json::Value::Null); properties.insert("judgement".to_string(), serde_json::json!(graph_enrich::PENDING_LABEL)); }
                            edges.push(GeoGraphEdge { edge_id, from_node: nid_j, to_node: nid_i, edge_type: GeoEdgeType::AdministrativePartOf, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties, ..Default::default() });
                            edge_nominations.push(judge::Nomination { id: edge_id, site: "geo:administrative_part_of", nominated_by: "a deeper admin level and the centroid inside the other's outline (rule)".to_string(),
                                question: format!("Region \"{}\" (admin level {}) has its centroid inside region \"{}\" (admin level {}). Is the first an ADMINISTRATIVE PART of the second (as a county is of a state), rather than an enclave or an independent unit inside its outline?", rj.name.as_deref().unwrap_or("unnamed"), al_j, ri.name.as_deref().unwrap_or("unnamed"), al_i) });
                            edge_id += 1;
                        }
                    }
                }
            }
        }
    }

    // ── ROUTES ──
    let route_node_ids: Vec<(u64, u64)> = analysis.routes.iter().map(|r| {
        let rn_id = node_id;
        nodes.push(GeoGraphNode {
            node_id: rn_id, node_type: GeoNodeType::RouteNode,
            content: format!("Route [{}]: {:?} len={:.0}m speed={:?}kmh class={:?}", shown_type(&r.route_type, run_judge), r.name.as_deref().unwrap_or("unnamed"), r.length_m, r.speed_kmh, r.road_class),
            length_m: Some(r.length_m),
            route_type: (if not_stated::is_stated(&r.route_type) { Some(format!("{:?}",r.route_type)) } else { None }),
            name: r.name.clone(),
            // Use midpoint as representative point
            point: r.geometry.points.get(r.geometry.points.len() / 2).cloned(),
            materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Route/{}", project_id, graph_id, r.route_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw: Vec<String> = vec!["route".into()]; if not_stated::is_stated(&r.route_type) { kw.push(format!("{:?}",r.route_type).to_lowercase()); }; if let Some(ref n) = r.name { kw.push(n.to_lowercase()); } kw },
            hotness_score: 0.0,
            // 2026-11-27: the FULL line (GeoJSON) is kept on the node (was stripped)
            attributes: HashMap::from([("geometry".to_string(), serde_json::json!({"type": "LineString", "coordinates": r.geometry.points.iter().map(|p| vec![p.lon, p.lat]).collect::<Vec<_>>()}))]),
            ..Default::default()
        });
        edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: rn_id, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Route passes through regions that contain any of its points. 2026-11-27: EVERY point is tested (was ~3 sampled points: most
        // crossings were missed, and the `break` linked only the first region per sampled point); holes honoured; one edge per region.
        let mut seen_regions: std::collections::HashSet<u64> = std::collections::HashSet::new();
        for pt in r.geometry.points.iter() {
            for (reg_data, &(_, reg_nid)) in analysis.regions.iter().zip(region_node_ids.iter()) {
                if !seen_regions.contains(&reg_nid) && point_in_polygon(pt, &reg_data.polygon.exterior) && !reg_data.polygon.holes.iter().any(|h| h.len() >= 3 && point_in_polygon(pt, h)) {
                    seen_regions.insert(reg_nid);
                    edges.push(GeoGraphEdge { edge_id, from_node: rn_id, to_node: reg_nid, edge_type: GeoEdgeType::RoutesThrough, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, ..Default::default() });
                    edge_id += 1;   // (no `break`: a point inside nested regions links to each)
                }
            }
        }

        node_id += 1;
        (r.route_id, rn_id)
    }).collect();

    // ── LOCATIONS ──
    let location_node_ids: Vec<(u64, u64)> = analysis.locations.iter().map(|loc| {
        let lid = node_id;
        nodes.push(GeoGraphNode {
            node_id: lid, node_type: GeoNodeType::LocationNode,
            content: format!("Location [{}]: {:?} ({:.5},{:.5}) acc={:?}m", shown_type(&loc.location_type, run_judge), loc.name.as_deref().unwrap_or("unnamed"), loc.point.lat, loc.point.lon, loc.accuracy_m),
            point: Some(loc.point.clone()),
            elevation_m: loc.elevation_m,
            name: loc.name.clone(),
            materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Location/{}", project_id, graph_id, loc.location_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut kw: Vec<String> = vec!["location".into()]; if not_stated::is_stated(&loc.location_type) { kw.push(format!("{:?}",loc.location_type).to_lowercase()); }; if let Some(ref n) = loc.name { kw.push(n.to_lowercase()); } kw },
            hotness_score: 0.0,
            embedding_hint: Some(format!("location:{} type: {} at ({:.4},{:.4})", loc.name.as_deref().filter(|n| !not_stated::is_unknown_label(n)).map(|n| format!(" {n}")).unwrap_or_default(), shown_type(&loc.location_type, run_judge), loc.point.lat, loc.point.lon)),   // 2026-12-16: an unnamed location is not named "unknown"
            timestamp: loc.timestamp,
            ..Default::default()
        });
        edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: lid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Location inside which regions. 2026-12-25 (master prompt 0.14, W1.3e): EVERY region that contains the point, holes honoured (it was the FIRST in analysis order only, holes
        // ignored), as routes and trajectories already were.
        for (reg_data, &(_, reg_nid)) in analysis.regions.iter().zip(region_node_ids.iter()) {
            if point_in_polygon(&loc.point, &reg_data.polygon.exterior) && !reg_data.polygon.holes.iter().any(|h| h.len() >= 3 && point_in_polygon(&loc.point, h)) {
                edges.push(GeoGraphEdge { edge_id, from_node: lid, to_node: reg_nid, edge_type: GeoEdgeType::LocatedIn, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }

        node_id += 1;
        (loc.location_id, lid)
    }).collect();

    // ── POINTS OF INTEREST ──
    for poi in &analysis.pois {
        let pid = node_id;
        nodes.push(GeoGraphNode {
            node_id: pid, node_type: GeoNodeType::POINode,
            content: format!("POI [{}]: {} ({:.5},{:.5})", poi.poi_type, poi.name, poi.point.lat, poi.point.lon),
            point: Some(poi.point.clone()),
            poi_type: Some(poi.poi_type.clone()),
            name: Some(poi.name.clone()),
            materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/POI/{}", project_id, graph_id, poi.poi_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["poi".into(), poi.poi_type.to_lowercase(), poi.name.to_lowercase()],
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: pid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // LIVE NODE EVENT (2026-10-19, additive — same pattern as 3D's
        // first real producer). Fire-and-forget, never awaited inline.
        {
            let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".into());
            let p_id = project_id;
            let g_id = graph_id;
            let n_id = pid;
            let poi_type = poi.poi_type.clone();
            tokio::spawn(async move {
                let client = reqwest::Client::new();
                if graph_enrich::replaying() { return; } let _ = client.post(format!("{host}/orchestration/node-event")).header("x-oz-internal", std::env::var("OZONE_INTERNAL_TOKEN").unwrap_or_default()).header("x-ozone-trace", std::env::var("OZONE_TRACE_ID").unwrap_or_default())
                    .json(&serde_json::json!({
                        "project_id": p_id,
                        "modality": "geospatial",
                        "graph_id": g_id,
                        "node_id": n_id,
                        "related_node_id": serde_json::Value::Null,
                        "node_type": format!("POI:{}", poi_type),
                        "operation": "node_created",
                    }))
                    .timeout(std::time::Duration::from_secs(2))
                    .send().await;
            });
        }

        // POI inside which regions. 2026-12-25 (W1.3e): EVERY region that contains the point, holes honoured (it was the first in analysis order only, holes ignored).
        for (reg_data, &(_, reg_nid)) in analysis.regions.iter().zip(region_node_ids.iter()) {
            if point_in_polygon(&poi.point, &reg_data.polygon.exterior) && !reg_data.polygon.holes.iter().any(|h| h.len() >= 3 && point_in_polygon(&poi.point, h)) {
                edges.push(GeoGraphEdge { edge_id, from_node: reg_nid, to_node: pid, edge_type: GeoEdgeType::ContainsPOI, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── TRAJECTORIES ──
    // TrajectoryPointNode (2026-12-16): a series is ONE node (operator rule), so only the two ENDS of a trajectory get one (see below); a fix with a stated name, stop or waypoint flag would also qualify, and
    // TrajectoryPoint states none today.
    for traj in &analysis.trajectories {
        let tid = node_id;
        nodes.push(GeoGraphNode {
            node_id: tid, node_type: GeoNodeType::TrajectoryNode,
            content: format!("Trajectory: entity={:?} type={:?} pts={} dist={:.0}m spd={:?}m/s",
                traj.entity_id.as_deref().unwrap_or("?"), traj.entity_type.as_deref().unwrap_or("?"),
                traj.points.len(), traj.total_distance_m, traj.mean_speed_ms),
            length_m: Some(traj.total_distance_m),
            bounding_box: Some(traj.bounding_box.clone()),
            timestamp: Some(traj.start_time),
            materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Trajectory/{}", project_id, graph_id, traj.trajectory_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: {
                let mut kw = vec!["trajectory".into()];
                if let Some(ref et) = traj.entity_type { kw.push(et.to_lowercase()); }
                kw
            },
            hotness_score: 0.0,
            // 2026-11-27: the FULL track (GeoJSON line + per-point timestamps) is kept on the node (was stripped)
            attributes: HashMap::from([("geometry".to_string(), serde_json::json!({"type": "LineString", "coordinates": traj.points.iter().map(|p| vec![p.point.lon, p.point.lat]).collect::<Vec<_>>()})), ("timestamps".to_string(), serde_json::json!(traj.points.iter().map(|p| serde_json::to_value(&p.timestamp).unwrap_or(serde_json::Value::Null)).collect::<Vec<_>>()))]),
            ..Default::default()
        });
        edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: tid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Trajectory through regions. 2026-11-27: EVERY point is tested (was ~5 sampled points); holes honoured; one edge per region.
        let mut seen_regions: std::collections::HashSet<u64> = std::collections::HashSet::new();
        for tp in traj.points.iter() {
            for (reg_data, &(_, reg_nid)) in analysis.regions.iter().zip(region_node_ids.iter()) {
                if !seen_regions.contains(&reg_nid) && point_in_polygon(&tp.point, &reg_data.polygon.exterior) && !reg_data.polygon.holes.iter().any(|h| h.len() >= 3 && point_in_polygon(&tp.point, h)) {
                    seen_regions.insert(reg_nid);
                    edges.push(GeoGraphEdge { edge_id, from_node: tid, to_node: reg_nid, edge_type: GeoEdgeType::TrajectoryPassesThrough, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, ..Default::default() });
                    edge_id += 1;   // (no `break`: a point inside nested regions links to each)
                }
            }
        }
        node_id += 1;
        // THE TWO ENDS (2026-12-16): the first and the last fix of a stated trajectory are facts of the series itself (its start and its end), not a choice, so each is a TrajectoryPointNode with the attributes the fix states.
        // A series is still ONE node (the trajectory above carries every point); no other fix gets a node, and a one-fix trajectory has only a start.
        for (role, fix) in [("start", traj.points.first()), ("end", if traj.points.len() > 1 { traj.points.last() } else { None })] {
            let Some(tp) = fix else { continue };
            let pid = node_id;
            node_id += 1;
            let mut attributes: HashMap<String, serde_json::Value> = HashMap::new();
            attributes.insert("role".to_string(), serde_json::json!(role));
            attributes.insert("trajectory_id".to_string(), serde_json::json!(traj.trajectory_id));
            if let Some(v) = tp.speed_ms { attributes.insert("speed_ms".to_string(), serde_json::json!(v)); }
            if let Some(v) = tp.heading_deg { attributes.insert("heading_deg".to_string(), serde_json::json!(v)); }
            if let Some(v) = tp.accuracy_m { attributes.insert("accuracy_m".to_string(), serde_json::json!(v)); }
            nodes.push(GeoGraphNode {
                node_id: pid, node_type: GeoNodeType::TrajectoryPointNode,
                content: format!("Trajectory {role} fix: lat {:.6}, lon {:.6} at t={}", tp.point.lat, tp.point.lon, tp.timestamp),
                point: Some(tp.point.clone()), timestamp: Some(tp.timestamp),
                materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Trajectory/{}/{}", project_id, graph_id, traj.trajectory_id, role)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                keywords: vec!["trajectory-fix".into(), role.to_string()],
                hotness_score: 0.0, attributes,
                ..Default::default()
            });
            edges.push(GeoGraphEdge { edge_id, from_node: tid, to_node: pid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            edge_id += 1;
        }
    }

    // ── TERRAIN MODELS ──
    for terrain in &analysis.terrain_models {
        let tmid = node_id;
        nodes.push(GeoGraphNode {
            node_id: tmid, node_type: GeoNodeType::TerrainModelNode,
            content: format!("Terrain [{:?}]: res={:.1}m elev={:.0}–{:.0}m datum={:?}",
                terrain.model_type, terrain.resolution_m, terrain.min_elevation_m, terrain.max_elevation_m, terrain.vertical_datum),
            bounding_box: Some(terrain.bounding_box.clone()),
            elevation_m: Some(terrain.mean_elevation_m),
            materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Terrain/{}", project_id, graph_id, terrain.model_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["terrain".into(), format!("{:?}", terrain.model_type).to_lowercase()],
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: tmid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Routes affected by terrain. 2026-12-25 (W1.3e): it joined EVERY route to EVERY terrain model, near or far, and no judge saw it. A route is nominated only when the model's
        // extent covers part of it (a route point inside the model's bounding box); each pair is asked in the judged pass and the edge stays whatever the verdict. A route
        // outside the extent gets no edge, and is counted on the model's node.
        let mut outside = 0usize;
        let in_box = |p: &GeoPoint| p.lon >= terrain.bounding_box.min_lon && p.lon <= terrain.bounding_box.max_lon && p.lat >= terrain.bounding_box.min_lat && p.lat <= terrain.bounding_box.max_lat;
        for (route_data, &(_, route_nid)) in analysis.routes.iter().zip(route_node_ids.iter()) {
            if !route_data.geometry.points.iter().any(|p| in_box(p)) { outside += 1; continue; }
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), serde_json::json!("part of the route lies inside the terrain model's extent"));
            if !run_judge { properties.insert("judged".to_string(), serde_json::Value::Null); properties.insert("judgement".to_string(), serde_json::json!(graph_enrich::PENDING_LABEL)); }
            edges.push(GeoGraphEdge { edge_id, from_node: tmid, to_node: route_nid, edge_type: GeoEdgeType::ElevationAffects, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties, ..Default::default() });
            edge_nominations.push(judge::Nomination { id: edge_id, site: "geo:elevation_affects", nominated_by: "part of the route lies inside the terrain model's bounding box (rule)".to_string(),
                question: format!("Terrain model {:?} (elevation {:.0} to {:.0} m over its extent, resolution {:.1} m) covers part of route \"{}\" ({:.0} m long). Does this terrain's relief AFFECT this route (its grade, its passability, its course)?", terrain.model_type, terrain.min_elevation_m, terrain.max_elevation_m, terrain.resolution_m, route_data.name.as_deref().unwrap_or("unnamed"), route_data.length_m) });
            edge_id += 1;
        }
        if outside > 0 {
            if let Some(n) = nodes.iter_mut().find(|n| n.node_id == tmid) {
                n.attributes.insert("routes_outside_extent".to_string(), serde_json::json!(format!("{outside} route(s) lie outside this model's extent: no ElevationAffects edge is drawn for them")));
            }
        }

        // Terrain cross-modal: → Depth (115) DSM/DTM
        edges.push(GeoGraphEdge { edge_id, from_node: tmid, to_node: tmid, edge_type: GeoEdgeType::AnchorDepthCloud, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("depth")); p }, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── COVERAGE AREAS ──
    for cov in &analysis.coverage_areas {
        let cid = node_id;
        nodes.push(GeoGraphNode {
            node_id: cid, node_type: GeoNodeType::CoverageAreaNode,
            content: format!("Coverage [{:?}]: mode={} limit={:.0}{} area={:.2}km²",
                cov.coverage_type, cov.mode, cov.time_or_distance_limit, cov.unit, cov.reachable_area_km2),
            point: Some(cov.origin.clone()),
            area_km2: Some(cov.reachable_area_km2),
            materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Coverage/{}", project_id, graph_id, cov.coverage_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["coverage".into(), cov.mode.to_lowercase()],
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── VIEWSHEDS ──
    for vs in &analysis.viewsheds {
        let vid = node_id;
        nodes.push(GeoGraphNode {
            node_id: vid, node_type: GeoNodeType::ViewshedNode,
            content: format!("Viewshed: obs=({:.4},{:.4}) h={:.1}m range={:.0}m visible={:.1}km²",
                vs.observer_point.lat, vs.observer_point.lon, vs.observer_height_m, vs.max_range_m, vs.visible_area_km2),
            point: Some(vs.observer_point.clone()),
            area_km2: Some(vs.visible_area_km2 as f64),
            materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Viewshed/{}", project_id, graph_id, vs.viewshed_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["viewshed".into(), "visibility".into()], hotness_score: 0.0, ..Default::default()
        });
        edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: vid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Locations visible from this viewshed
        for (loc_data, &(_, loc_nid)) in analysis.locations.iter().zip(location_node_ids.iter()) {
            if point_in_polygon(&loc_data.point, &vs.polygon.exterior) {
                edges.push(GeoGraphEdge { edge_id, from_node: vid, to_node: loc_nid, edge_type: GeoEdgeType::VisibleFrom, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── FLOOD ZONES ──
    for fz in &analysis.flood_zones {
        let fid = node_id;
        nodes.push(GeoGraphNode {
            node_id: fid, node_type: GeoNodeType::FloodZoneNode,
            content: format!("FloodZone [{}]: risk={:?} return={:?}yr area={:.2}km²", shown_type(&fz.zone_type, run_judge), fz.risk_level, fz.return_period_years, fz.polygon.area_m2 / 1e6),
            area_km2: Some(fz.polygon.area_m2 / 1e6),
            materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/FloodZone/{}", project_id, graph_id, fz.zone_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["flood-zone".into(), format!("{:?}", fz.risk_level).to_lowercase()],
            hotness_score: 0.0,
            ..Default::default()
        });
        edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: fid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;

        // Locations within flood zone
        for (loc_data, &(_, loc_nid)) in analysis.locations.iter().zip(location_node_ids.iter()) {
            if point_in_polygon(&loc_data.point, &fz.polygon.exterior) {
                edges.push(GeoGraphEdge { edge_id, from_node: loc_nid, to_node: fid, edge_type: GeoEdgeType::WithinFloodZone, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, ..Default::default() });
                edge_id += 1;
            }
        }
        node_id += 1;
    }

    // ── CHANGE REGIONS ──
    for chg in &analysis.change_regions {
        let cid = node_id;
        nodes.push(GeoGraphNode {
            node_id: cid, node_type: GeoNodeType::ChangeRegionNode,
            content: format!("GeoChange [{}]: before={:?} after={:?} area={:.2}km²", not_stated::shown(&chg.change_type), chg.before_date, chg.after_date, chg.area_changed_km2),
            area_km2: Some(chg.area_changed_km2),
            materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Change/{}", project_id, graph_id, chg.change_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: { let mut __kw: Vec<String> = vec!["change".into()]; if not_stated::is_stated(&chg.change_type) { __kw.push(format!("{:?}", chg.change_type).to_lowercase()); } __kw },
            hotness_score: 0.0, ..Default::default()
        });
        edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: cid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // ── GEOCODED PLACES ──
    for place in &analysis.geocoded_places {
        let pid = node_id;
        nodes.push(GeoGraphNode {
            node_id: pid, node_type: GeoNodeType::GeocodedPlaceNode,
            content: format!("Geocoded: '{}' → {} ({:.5},{:.5})",
                place.query, place.display_name, place.point.lat, place.point.lon),
            point: Some(place.point.clone()),
            name: Some(place.display_name.clone()),
            materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Place/{}", project_id, graph_id, place.place_id)),
            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
            keywords: vec!["geocoded".into(), place.place_type.to_lowercase()],
            hotness_score: 0.0,
            ..Default::default()
        });
        // 2026-12-25 (W1.3e): the geocoder answers one name with several places, and the rule kept them all with equal standing; nobody asked which one the text means. A result
        // that carries its passage is asked in the judged pass (the node stays whatever the verdict, which goes on it); in the structural pass it waits.
        if let Some(passage) = place.context.as_ref() {
            if !run_judge {
                if let Some(n) = nodes.last_mut() { n.attributes.insert("judgement".to_string(), serde_json::json!(graph_enrich::PENDING_LABEL)); }
            }
            node_nominations.push(judge::Nomination { id: pid, site: "geo:place_reference_resolves_to", nominated_by: "the geocoder's result for a name the text contains (rule)".to_string(),
                question: format!("A text says: \"{}\". The geocoder was asked for \"{}\"; this result is \"{}\" ({}) at lat {:.6}, lon {:.6}. Does the text's reference mean THIS place?", passage, place.query, place.display_name, place.place_type, place.point.lat, place.point.lon) });
        }
        edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: pid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
        edge_id += 1;
        // Cross-modal: geocoded from text (100)
        edges.push(GeoGraphEdge { edge_id, from_node: pid, to_node: pid, edge_type: GeoEdgeType::DescribedByText, weight: 1.0, provenance: EdgeProvenance::DerivedFromCrossModal, version: 1, properties: { let mut p = HashMap::new(); p.insert("target_modality".into(), serde_json::json!("text")); p.insert("query".into(), serde_json::json!(&place.query)); p }, ..Default::default() });
        edge_id += 1; node_id += 1;
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): TOPOLOGY ON BOUNDING BOXES (`basis: bbox` — exact polygon predicates need the geometry, not done here): A `Within` B / B `Encloses` A (A's box inside B's, not identical), `Overlaps` (interiors intersect, neither contains the other), `Borders` (boxes touch along an edge/corner, interiors disjoint). `Intersects`, `Adjacent`, `NeighborOf` are unions/synonyms of these on boxes (or need a distance rule) and are reserved, not duplicated.
    {
        let bx: Vec<(u64, f64, f64, f64, f64)> = nodes.iter().filter_map(|n| n.bounding_box.as_ref().map(|b| (n.node_id, b.min_lon, b.min_lat, b.max_lon, b.max_lat))).collect();
        // F7 (EDITED 2026-11-25): exact shells for region nodes — the bbox relation only NOMINATES a candidate pair; when both have exact polygons the exact relation decides (basis "exact"), else the bbox relation stands (basis "bbox"). Holes not used yet (stated).
        let exact: HashMap<u64, Vec<[f64; 2]>> = region_node_ids.iter().filter_map(|(rid, nid)| analysis.regions.iter().find(|r| r.region_id == *rid).map(|r| (*nid, r.polygon.exterior.iter().map(|p| [p.lon, p.lat]).collect()))).collect();
        // 2026-12-05: the same regions' polygons, to measure how much boundary a contacting pair SHARES (Borders versus Adjacent below)
        let polys: HashMap<u64, &GeoPolygon> = region_node_ids.iter().filter_map(|(rid, nid)| analysis.regions.iter().find(|r| r.region_id == *rid).map(|r| (*nid, &r.polygon))).collect();
        // 2026-12-25 (W1.3e): a relation read from two BOUNDING BOXES alone (a pair without exact outlines) is a nomination, not a measurement. Each edge says so, waits for the
        // judged pass, and is asked with both nodes' own statements. The edges stay whatever the verdict.
        let said = |id: u64| nodes.iter().find(|n| n.node_id == id).map(|n| prefix_chars_safe(&n.content, 400).to_string()).unwrap_or_default();
        let mut boxed = |edges: &mut Vec<GeoGraphEdge>, edge_id: &mut u64, x: u64, y: u64, t: GeoEdgeType, what: &str| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), serde_json::json!(format!("two bounding boxes: {what}")));
            if !run_judge { properties.insert("judged".to_string(), serde_json::Value::Null); properties.insert("judgement".to_string(), serde_json::json!(graph_enrich::PENDING_LABEL)); }
            edges.push(GeoGraphEdge { edge_id: *edge_id, from_node: x, to_node: y, edge_type: t.clone(), weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            edge_nominations.push(judge::Nomination { id: *edge_id, site: "geo:bbox_relation", nominated_by: format!("two bounding boxes: {what} (a rule on the boxes; the pair has no exact outlines)"),
                question: format!("Place 1: {}. Place 2: {}. Their bounding boxes say: {}. Does the relation {:?} hold from place 1 to place 2?", said(x), said(y), what, t) });
            *edge_id += 1;
        };
        for i in 0..bx.len() { for j in (i + 1)..bx.len() {
            let (a, b) = (bx[i], bx[j]);
            let inter_x = a.1 <= b.3 && b.1 <= a.3; let inter_y = a.2 <= b.4 && b.2 <= a.4;
            if !(inter_x && inter_y) { continue; }
            let interior = a.1 < b.3 && b.1 < a.3 && a.2 < b.4 && b.2 < a.4;
            let a_in_b = b.1 <= a.1 && a.3 <= b.3 && b.2 <= a.2 && a.4 <= b.4; let b_in_a = a.1 <= b.1 && b.3 <= a.3 && a.2 <= b.2 && b.4 <= a.4;
            if let (Some(pa), Some(pb)) = (exact.get(&a.0), exact.get(&b.0)) {
                let rel = geodesy::exact_relation(pa, pb);
                let mk = |edges: &mut Vec<GeoGraphEdge>, eid: &mut u64, x: u64, y: u64, t: GeoEdgeType| { edges.push(GeoGraphEdge { edge_id: *eid, from_node: x, to_node: y, edge_type: t, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: { let mut p = HashMap::new(); p.insert("basis".to_string(), serde_json::json!("exact")); p }, ..Default::default() }); *eid += 1; };
                match rel { "within" => { mk(&mut edges, &mut edge_id, a.0, b.0, GeoEdgeType::Within); mk(&mut edges, &mut edge_id, b.0, a.0, GeoEdgeType::Encloses); } "encloses" => { mk(&mut edges, &mut edge_id, b.0, a.0, GeoEdgeType::Within); mk(&mut edges, &mut edge_id, a.0, b.0, GeoEdgeType::Encloses); } "overlaps" => mk(&mut edges, &mut edge_id, a.0, b.0, GeoEdgeType::Overlaps), "borders" => {
                    // 2026-12-05: the exact test says the two shells touch; how much boundary they SHARE decides the type — the one contact rule
                    // (geometry::contact_relation): a shared boundary length above zero is Borders, a single-point contact is Adjacent (declared but never written
                    // before). Measured on the same two polygons with the exact test's own contact tolerance (1e-9 of a degree) expressed in metres. When the
                    // shared length cannot be measured (no contact found at that tolerance, or a polygon the map does not hold) the exact test's verdict stands: Borders.
                    let shared = match (polys.get(&a.0), polys.get(&b.0)) { (Some(pa), Some(pb)) => geometry::contact_relation(pa, pb, 1e-9_f64.to_radians() * geometry::EARTH_R_M), _ => None };
                    mk(&mut edges, &mut edge_id, a.0, b.0, if matches!(shared, Some(("Adjacent", _))) { GeoEdgeType::Adjacent } else { GeoEdgeType::Borders });
                } _ => {} }
                continue;
            }                                       // identical boxes: no relation
            if a_in_b && b_in_a { continue; }   // identical boxes and no exact shapes: no relation from boxes alone
            if a_in_b { boxed(&mut edges, &mut edge_id, a.0, b.0, GeoEdgeType::Within, "the first box lies inside the second"); boxed(&mut edges, &mut edge_id, b.0, a.0, GeoEdgeType::Encloses, "the first box lies inside the second"); }
            else if b_in_a { boxed(&mut edges, &mut edge_id, b.0, a.0, GeoEdgeType::Within, "the second box lies inside the first"); boxed(&mut edges, &mut edge_id, a.0, b.0, GeoEdgeType::Encloses, "the second box lies inside the first"); }
            else if interior { boxed(&mut edges, &mut edge_id, a.0, b.0, GeoEdgeType::Overlaps, "the boxes overlap and neither holds the other"); }
            else { boxed(&mut edges, &mut edge_id, a.0, b.0, GeoEdgeType::Borders, "the boxes touch and their interiors do not overlap"); }
        } }
    }

    // PORTED 2026-11-26 from the graph-tool extractor (port-first): (1) POINT IN POLYGON, exact — every location point against every region
    // polygon: Within when inside the exterior ring and NOT inside any hole (the extractor used the outer ring only — a point in a hole counted as
    // inside; HOLES are honoured here). (2) NearTo — every location / region to its NEAREST other one (geodesic, parameter-free; the distance on
    // the edge). Exact all-pairs O(n^2) (capless OPEN: a cell-grid nearest search for very large collections, CAPLESS_HANDLING_REVIEW).
    // Recorded, not done here: region-region exact relations use the exterior shell only (holes not yet in geodesy::exact_relation); GPX
    // 50-point segment chunks (elevation_profiles carry the gain / loss per route).
    {
        let ll = |p: &GeoPoint| [p.lon, p.lat];
        for (loc, &(_, lnid)) in analysis.locations.iter().zip(location_node_ids.iter()) {
            let pt = ll(&loc.point);
            for r in &analysis.regions {
                let Some(&(_, rnid)) = region_node_ids.iter().find(|(id, _)| *id == r.region_id) else { continue };
                let ext: Vec<[f64; 2]> = r.polygon.exterior.iter().map(ll).collect();
                if ext.len() < 3 || !geodesy::pip(pt, &ext) { continue; }
                if r.polygon.holes.iter().any(|h| { let hr: Vec<[f64; 2]> = h.iter().map(ll).collect(); hr.len() >= 3 && geodesy::pip(pt, &hr) }) { continue; }
                let mut pr = HashMap::new(); pr.insert("basis".to_string(), serde_json::json!("exact point-in-polygon (holes honoured)"));
                edges.push(GeoGraphEdge { edge_id, from_node: lnid, to_node: rnid, edge_type: GeoEdgeType::Within, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: pr, ..Default::default() });
                edge_id += 1;
            }
        }
        let pts: Vec<(u64, GeoPoint)> = analysis.locations.iter().zip(location_node_ids.iter()).map(|(l, &(_, n))| (n, l.point.clone()))
            .chain(analysis.regions.iter().filter_map(|r| region_node_ids.iter().find(|(id, _)| *id == r.region_id).map(|&(_, n)| (n, r.polygon.centroid.clone())))).collect();
        let mut near_pairs: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new();
        for (i, (ni, pi)) in pts.iter().enumerate() {
            // 2026-12-25 (W1.3e): it was the NEAREST other one only. Now every other one within twice the nearest's distance (a place with several places as near as its nearest
            // was asked about one). Each pair is written once: a pair is in the graph when EITHER place nominates the other (the two thresholds can differ).
            let mut others: Vec<(usize, u64, f64)> = pts.iter().enumerate().filter(|(j, _)| *j != i).map(|(j, (nj, pj))| (j, *nj, haversine_distance_m(pi, pj))).collect();
            others.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
            let Some(&(_, _, nearest)) = others.first() else { continue };
            for (_, nj, d) in others.iter().filter(|(_, _, d)| *d <= nearest * 2.0) {
                let pair = if *ni < *nj { (*ni, *nj) } else { (*nj, *ni) };
                if !near_pairs.insert(pair) { continue; }
                let mut pr = HashMap::new(); pr.insert("distance_m".to_string(), serde_json::json!(d)); pr.insert("basis".to_string(), serde_json::json!(format!("haversine distance to the nearest other location / region (centroid), or to one within twice that distance (the nearest is {:.0} m)", nearest)));
                edges.push(GeoGraphEdge { edge_id, from_node: *ni, to_node: *nj, edge_type: GeoEdgeType::NearTo, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: pr, ..Default::default() });
                edge_id += 1;
            }
        }
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): ROUTE CONNECTIVITY — two routes `ConnectsTo` each other when an ENDPOINT of one equals an endpoint of the other EXACTLY
    // (same lon/lat as stored; no snapping tolerance — a near-miss is not asserted as a junction). The shared point is kept on the edge. Interior crossings are not tested
    // here (they need segment intersection and the operator's call on whether a crossing without a node is a junction — over/underpasses).
    {
        let ends: Vec<(u64, [(f64, f64); 2])> = analysis.routes.iter().filter_map(|r| { let c = &r.geometry.points; let (f, l) = (c.first()?, c.last()?); let nid = route_node_ids.iter().find(|(id, _)| *id == r.route_id)?.1; Some((nid, [(f.lon, f.lat), (l.lon, l.lat)])) }).collect();
        for i in 0..ends.len() { for j in (i + 1)..ends.len() {
            if let Some(p) = ends[i].1.iter().find(|p| ends[j].1.contains(p)) {
                let mut pr = HashMap::new(); pr.insert("junction_lon_lat".to_string(), serde_json::json!([p.0, p.1]));
                edges.push(GeoGraphEdge { edge_id, from_node: ends[i].0, to_node: ends[j].0, edge_type: GeoEdgeType::ConnectsTo, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties: pr, ..Default::default() }); edge_id += 1;
            }
        } }
    }

    // ROAD NETWORK (2026-12-15): NetworkNodeGeo at every junction (a vertex routes share exactly, or a route's end) and NetworkEdgeGeo for every stretch of a route between two junctions, with its geodesic
    // length. Built from the routes' own vertices (roadnet.rs: the definition and its tests); a crossing without a shared vertex is not a junction; nothing is snapped.
    {
        let input: Vec<(u64, Vec<[f64; 2]>)> = analysis.routes.iter().map(|r| (r.route_id, r.geometry.points.iter().map(|p| [p.lon, p.lat]).collect())).collect();
        let (junctions, stretches) = roadnet::build(&input);
        let mut jnid: Vec<u64> = Vec::new();
        for (ji, j) in junctions.iter().enumerate() {
            let id = node_id; node_id += 1; jnid.push(id);
            nodes.push(GeoGraphNode { node_id: id, node_type: GeoNodeType::NetworkNodeGeo,
                content: format!("Junction ({:.6}, {:.6}): {} route(s), {} stretch end(s)", j.point[0], j.point[1], j.routes.len(), j.stretch_ends),
                point: Some(GeoPoint { lon: j.point[0], lat: j.point[1], alt_m: None, crs: None }),
                materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Junction/{}", project_id, graph_id, ji)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["junction".into(), "network".into()], hotness_score: 0.0,
                attributes: HashMap::from([("route_ids".to_string(), serde_json::json!(j.routes)), ("stretch_ends".to_string(), serde_json::json!(j.stretch_ends))]), ..Default::default() });
            edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: id, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
        }
        for (si, st) in stretches.iter().enumerate() {
            let id = node_id; node_id += 1;
            nodes.push(GeoGraphNode { node_id: id, node_type: GeoNodeType::NetworkEdgeGeo,
                content: format!("Stretch {} of route {}: {:.1} m over {} vertices", si, st.route_id, st.length_m, st.vertices),
                length_m: Some(st.length_m),
                materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Stretch/{}", project_id, graph_id, si)),
                provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["stretch".into(), "network".into()], hotness_score: 0.0,
                attributes: HashMap::from([("route_id".to_string(), serde_json::json!(st.route_id)), ("vertices".to_string(), serde_json::json!(st.vertices))]), ..Default::default() });
            if let Some(&(_, rn)) = route_node_ids.iter().find(|(rid, _)| *rid == st.route_id) { edges.push(GeoGraphEdge { edge_id, from_node: rn, to_node: id, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1; }
            for end in [st.from, st.to] { edges.push(GeoGraphEdge { edge_id, from_node: id, to_node: jnid[end], edge_type: GeoEdgeType::ConnectsTo, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1; if st.from == st.to { break; } }
        }
    }

    // K17 (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14): PRODUCT STEP — `elevation_profiles` are in the analysis but were never graphed: one ElevationProfileNode each (length, min/max elevation, cumulative gain/loss, sample count) and `HasElevationProfile` route → profile when `profile.route_id` matches a route node (exact id). A profile with no route id stays linked only to the root.
    for ep in &analysis.elevation_profiles {
        let pid = node_id; node_id += 1;
        nodes.push(GeoGraphNode { node_id: pid, node_type: GeoNodeType::ElevationProfileNode, content: format!("Elevation profile: {:.0} m, {:.1}–{:.1} m, +{:.1}/−{:.1} m, {} samples", ep.total_length_m, ep.min_elevation_m, ep.max_elevation_m, ep.cumulative_gain_m, ep.cumulative_loss_m, ep.samples.len()), length_m: Some(ep.total_length_m), materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/ElevationProfile/{}", project_id, graph_id, ep.profile_id)), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["elevation-profile".into()], hotness_score: 0.0, ..Default::default() });
        edges.push(GeoGraphEdge { edge_id, from_node: root_id, to_node: pid, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
        if let Some(rid) = ep.route_id { if let Some(&(_, rn)) = route_node_ids.iter().find(|(id, _)| *id == rid) {
            edges.push(GeoGraphEdge { edge_id, from_node: rn, to_node: pid, edge_type: GeoEdgeType::HasElevationProfile, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() }); edge_id += 1;
        } }
    }

    // ServedBy (2026-12-02): a point of interest that lies inside a coverage area's polygon (outer ring, not in a hole) — measured geometry, no tolerance
    {
        let by_path = |nodes: &Vec<GeoGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        for cov in &analysis.coverage_areas {
            if cov.polygon.exterior.len() < 3 { continue; }
            let Some(cn) = by_path(&nodes, format!("/Coverage/{}", cov.coverage_id)) else { continue };
            for poi in &analysis.pois {
                if !point_in_polygon(&poi.point, &cov.polygon.exterior) || cov.polygon.holes.iter().any(|h| h.len() >= 3 && point_in_polygon(&poi.point, h)) { continue; }
                let Some(pn) = by_path(&nodes, format!("/POI/{}", poi.poi_id)) else { continue };
                let mut properties = HashMap::new();
                properties.insert("basis".to_string(), serde_json::json!("the point lies inside the coverage polygon"));
                edges.push(GeoGraphEdge { edge_id, from_node: pn, to_node: cn, edge_type: GeoEdgeType::ServedBy, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                edge_id += 1;
            }
        }
    }

    // OnRoute / LocatedAt (2026-12-03, JUDGED). Nominations: each point of interest's NEAREST route (no distance cut-off); a location whose name equals a geocoded query.
    // 2026-12-25 (master prompt 0.14, W1.3e): both nominators were narrower than the question. A point is asked about every route within TWICE the nearest's distance; a location is
    // asked about every geocoded place within twice the distance of the nearest one, named like it or not (whether two places are the same is a question of identity, and a
    // nominator is no entry ticket to it). Each pair is asked once.
    if run_judge {
        let by_path = |nodes: &Vec<GeoGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // distance in metres from a point to a segment, on a local flat projection (a nomination measure only)
        let seg_m = |p: &GeoPoint, a: &GeoPoint, b: &GeoPoint| -> f64 {
            let k = p.lat.to_radians().cos() * 111_320.0;
            let (ax, ay) = ((a.lon - p.lon) * k, (a.lat - p.lat) * 110_540.0);
            let (bx, by) = ((b.lon - p.lon) * k, (b.lat - p.lat) * 110_540.0);
            let (dx, dy) = (bx - ax, by - ay);
            let len = dx * dx + dy * dy;
            let t = if len > 0.0 { (-(ax * dx + ay * dy) / len).clamp(0.0, 1.0) } else { 0.0 };
            ((ax + t * dx).powi(2) + (ay + t * dy).powi(2)).sqrt()
        };
        let mut nominations: Vec<(u64, u64, GeoEdgeType, &'static str, &'static str, String)> = Vec::new();
        for poi in &analysis.pois {
            let mut by_distance: Vec<(f64, &GeoRoute)> = analysis.routes.iter()
                .filter_map(|r| r.geometry.points.windows(2).map(|w| seg_m(&poi.point, &w[0], &w[1])).min_by(|a, b| a.total_cmp(b)).map(|d| (d, r)))
                .collect();
            by_distance.sort_by(|a, b| a.0.total_cmp(&b.0));
            let Some(&(nearest, _)) = by_distance.first() else { continue };
            for (d, route) in by_distance.iter().filter(|(d, _)| *d <= nearest * 2.0) {
                let (Some(pn), Some(rn)) = (by_path(&nodes, format!("/POI/{}", poi.poi_id)), by_path(&nodes, format!("/Route/{}", route.route_id))) else { continue };
                nominations.push((pn, rn, GeoEdgeType::OnRoute, "geo:on_route", "the nearest route to the point, or one within twice that distance", format!(
                    "Point of interest \"{}\" ({}) at lat {:.6}, lon {:.6}. Candidate route \"{}\" ({}, {:.0} m long), {:.1} m away (the nearest route is {:.1} m away). Is this point on that route (not merely near it)?",
                    poi.name, poi.poi_type, poi.point.lat, poi.point.lon, route.name.as_deref().unwrap_or("unnamed"), not_stated::shown(&route.route_type), route.length_m, d, nearest)));
            }
        }
        for loc in &analysis.locations {
            let Some(name) = loc.name.as_ref() else { continue };
            for place in analysis.geocoded_places.iter().filter(|g| g.query.eq_ignore_ascii_case(name)) {
                let (Some(ln), Some(gn)) = (by_path(&nodes, format!("/Location/{}", loc.location_id)), by_path(&nodes, format!("/Place/{}", place.place_id))) else { continue };
                nominations.push((ln, gn, GeoEdgeType::LocatedAt, "geo:located_at", "the location's name equals the geocoded query", format!(
                    "A location named \"{}\" at lat {:.6}, lon {:.6}. The geocoder's result for the same name is \"{}\" ({}) at lat {:.6}, lon {:.6}, {:.0} m away. Do they refer to the same place?",
                    name, loc.point.lat, loc.point.lon, place.display_name, place.place_type, place.point.lat, place.point.lon, haversine_distance_m(&loc.point, &place.point))));
            }
        }
        // 2026-12-25 (W1.3e): a location whose name differs from the query was never nominated. Now every geocoded place within twice the distance of the nearest one to each
        // location is asked about too; a place already asked about by its name above is not asked twice.
        for loc in &analysis.locations {
            let Some(ln) = by_path(&nodes, format!("/Location/{}", loc.location_id)) else { continue };
            let mut by_distance: Vec<(f64, &GeocodedPlace)> = analysis.geocoded_places.iter().map(|g| (haversine_distance_m(&loc.point, &g.point), g)).collect();
            by_distance.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let Some(&(nearest, _)) = by_distance.first() else { continue };
            for (d, place) in by_distance.iter().filter(|(d, _)| *d <= nearest * 2.0) {
                if loc.name.as_deref().map(|n| place.query.eq_ignore_ascii_case(n)).unwrap_or(false) { continue; }
                let Some(gn) = by_path(&nodes, format!("/Place/{}", place.place_id)) else { continue };
                nominations.push((ln, gn, GeoEdgeType::LocatedAt, "geo:located_at", "the nearest geocoded place to the location, or one within twice that distance", format!(
                    "A location named \"{}\" at lat {:.6}, lon {:.6}. A geocoded place \"{}\" (the geocoder's result for \"{}\", {}) is at lat {:.6}, lon {:.6}, {:.0} m away (the nearest is {:.0} m away). Do they refer to the same place?",
                    loc.name.as_deref().unwrap_or("unnamed"), loc.point.lat, loc.point.lon, place.display_name, place.query, place.place_type, place.point.lat, place.point.lon, d, nearest)));
            }
        }
        for (from, to, edge_type, site, nominated_by, q) in nominations {
            let ex = executor;
            let yes = judge::confirm(move |p: String| async move { ex.llm_zero_shot(&p, 20).await }, &q, true).await;
            let record = judge::verdict_record(site, nominated_by, &q, yes);
            if yes {
                let mut properties = HashMap::new();
                properties.insert("judgement".to_string(), record);
                edges.push(GeoGraphEdge { edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
                edge_id += 1;
            }
        }
    }

    // RESERVED TYPES MADE EMITTABLE (fork H, 2026-12-03): each edge is a statement of the analysis, an exact measurement, or a judged yes
    {
        let by = |nodes: &Vec<GeoGraphNode>, suffix: String| nodes.iter().find(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&suffix))).map(|n| n.node_id);
        // one node per path: an existing one is reused, a new one hangs under the root
        let node = |nodes: &mut Vec<GeoGraphNode>, edges: &mut Vec<GeoGraphEdge>, node_id: &mut u64, edge_id: &mut u64, node_type: GeoNodeType, path: String, content: String| -> u64 {
            let full = format!("/Modalities/Geospatial/Project_{}/Graph_{}/{}", project_id, graph_id, path);
            if let Some(n) = nodes.iter().find(|n| n.materialized_path.as_deref() == Some(full.as_str())) { return n.node_id; }
            let id = *node_id;
            *node_id += 1;
            nodes.push(GeoGraphNode { node_id: id, node_type, content, materialized_path: Some(full), provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1, keywords: vec!["stated".into()], hotness_score: 0.0, ..Default::default() });
            edges.push(GeoGraphEdge { edge_id: *edge_id, from_node: root_id, to_node: id, edge_type: GeoEdgeType::Contains, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default() });
            *edge_id += 1;
            id
        };
        let link = |edges: &mut Vec<GeoGraphEdge>, edge_id: &mut u64, from: u64, to: u64, edge_type: GeoEdgeType, basis: serde_json::Value| {
            let mut properties = HashMap::new();
            properties.insert("basis".to_string(), basis);
            edges.push(GeoGraphEdge { edge_id: *edge_id, from_node: from, to_node: to, edge_type, weight: 1.0, provenance: EdgeProvenance::DerivedFromPrompt, version: 1, properties, ..Default::default() });
            *edge_id += 1;
        };
        // Intersects: two region outlines whose edges properly cross (exact segment test on the stated vertices; containment and shared borders are other relations)
        let cross = |a: &GeoPoint, b: &GeoPoint, c: &GeoPoint, d: &GeoPoint| {
            let side = |p: &GeoPoint, q: &GeoPoint, r: &GeoPoint| (q.lon - p.lon) * (r.lat - p.lat) - (q.lat - p.lat) * (r.lon - p.lon);
            side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
        };
        for (i, a) in analysis.regions.iter().enumerate() {
            for b in analysis.regions.iter().skip(i + 1) {
                let (ra, rb) = (&a.polygon.exterior, &b.polygon.exterior);
                if ra.len() < 3 || rb.len() < 3 { continue; }
                let (Some(x), Some(y)) = (by(&nodes, format!("/Region/{}", a.region_id)), by(&nodes, format!("/Region/{}", b.region_id))) else { continue };
                if (0..ra.len()).any(|k| (0..rb.len()).any(|m| cross(&ra[k], &ra[(k + 1) % ra.len()], &rb[m], &rb[(m + 1) % rb.len()]))) {
                    link(&mut edges, &mut edge_id, x, y, GeoEdgeType::Intersects, serde_json::json!("outline edges cross"));
                }
                if let Some(rule) = analysis.stated_links.neighbor_distance_m {
                    let d = haversine_distance_m(&a.polygon.centroid, &b.polygon.centroid);
                    if d <= rule { link(&mut edges, &mut edge_id, x, y, GeoEdgeType::NeighborOf, serde_json::json!({ "rule": "centroid distance at most the caller's neighbor_distance_m", "distance_m": d, "neighbor_distance_m": rule })); }
                }
            }
        }
        for v in &analysis.stated_links.versions {
            let (Some(a), Some(b)) = (by(&nodes, format!("/{}", v.from)), by(&nodes, format!("/{}", v.to))) else { continue };
            link(&mut edges, &mut edge_id, a, b, GeoEdgeType::ChangedTo, serde_json::json!({ "from_date": v.from_date, "to_date": v.to_date }));
        }
        for t in analysis.stated_links.terrain_sources.iter().filter(|t| !t.dem.is_empty()) {
            let Some(f) = by(&nodes, format!("/{}", t.feature)) else { continue };
            let d = node(&mut nodes, &mut edges, &mut node_id, &mut edge_id, GeoNodeType::TerrainModelNode, format!("DEM/{}", t.dem), format!("Elevation model {}", t.dem));
            link(&mut edges, &mut edge_id, f, d, GeoEdgeType::DerivedFromTerrain, serde_json::json!("stated source of the feature"));
        }
    }

    // 2026-12-25 (W1.3e): the judged pass asks every nomination at its own site and writes the verdict on its edge. The edge stays whatever the verdict.
    if run_judge && (!edge_nominations.is_empty() || !node_nominations.is_empty()) {
        let owned = executor.clone();
        let ask = move |_site: &str, p: String| { let owned = owned.clone(); async move { owned.llm_zero_shot(&p, 20).await } };
        for (id, verdict, yes) in judge::judge_nominations(&edge_nominations, ask.clone()).await {
            if let Some(e) = edges.iter_mut().find(|e| e.edge_id == id) {
                e.properties.insert("judged".to_string(), serde_json::json!(yes));
                e.properties.insert("judgement".to_string(), verdict);
            }
        }
        for (id, verdict, yes) in judge::judge_nominations(&node_nominations, ask).await {
            if let Some(n) = nodes.iter_mut().find(|n| n.node_id == id) {
                n.attributes.insert("judged".to_string(), serde_json::json!(yes));
                n.attributes.insert("judgement".to_string(), verdict);
            }
        }
    }

    // ── HOOK 1: OnGraphCreated ──
    let mut save_errors: Vec<String> = Vec::new();
    if let Err(e) = executor.save_graph(&GeoGraph { graph_id, project_id, source_description: analysis.source_description.clone(), nodes: nodes.clone(), edges: edges.clone(), root_node_id: root_id, state: GraphStateType::Created, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: GraphStateType::Created, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: format!("Created: {} nodes {} edges", nodes.len(), edges.len()), step_index: None, timestamp: now.clone(), change_type: ChangeType::Created }], zero_shot_relations: vec![], zero_shot_rejected: vec![] }) {
        eprintln!("geospatial save_graph failed: file=assets/pipelines/modalities/geospatial/main.rs container={graph_id} stage=created error={e}");
        save_errors.push(format!("created: {e}"));
    }

    // ── HOOK 2: OnInferRelationships ──
    // 2026-12-18 (master prompt 0.13 B): every proposed relation is voted on, so the structural pass proposes none. The judged pass adds them (`EnrichGraph`), as the edge
    // this block makes.
    let (inferred, zs) = if run_judge { executor.infer_geographic_relationships_validated(&nodes).await } else { Default::default() };
    let (zs_accepted, zs_rejected) = (zs.accepted, zs.rejected);
    let valid: std::collections::HashSet<u64> = nodes.iter().map(|n| n.node_id).collect();
    for (from, to, etype, reason) in inferred {
        if valid.contains(&from) && valid.contains(&to) && from != to {
            edges.push(GeoGraphEdge { edge_id, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
            edge_id += 1;
        }
    }


    // ── HOOK 3: OnEdgeCompletion ──
    let mut deg: HashMap<u64, u32> = HashMap::new();
    for e in &edges { *deg.entry(e.from_node).or_insert(0) += 1; *deg.entry(e.to_node).or_insert(0) += 1; }
    let max_deg = deg.values().copied().max().unwrap_or(1) as f32;
    for n in &mut nodes { if let Some(&d) = deg.get(&n.node_id) { let _ = d as f32 / max_deg; /* 2026-11-26: graph degree (x 0.15) is NO LONGER written into hotness — hotness = OBSERVED USE only (doctrine); the degree is derivable from the edges */ } }

    let mut final_graph = GeoGraph { graph_id, project_id, source_description: analysis.source_description, nodes, edges, root_node_id: root_id, state: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, state_history: vec![GraphStateTransition { from: GraphStateType::Created, to: if run_judge { GraphStateType::SemanticEnriched } else { GraphStateType::Created }, timestamp: now.clone(), triggered_by_step: None }], created_at: now.clone(), updated_at: now.clone(), version: 1, version_notes: vec![VersionNote { version: 1, note: if run_judge { "Semantic enrichment complete".to_string() } else { graph_enrich::STRUCTURAL_NOTE.to_string() }, step_index: None, timestamp: now, change_type: if run_judge { ChangeType::EnrichedBySemantic } else { ChangeType::Created } }], zero_shot_relations: zs_accepted, zero_shot_rejected: zs_rejected };
    if let Err(e) = supplied_records::draw(&mut final_graph.nodes, &mut final_graph.edges, Some(final_graph.root_node_id), &supplied) {
        save_errors.push(format!("supplied records not drawn: {e}"));
    }
    if let Err(e) = executor.save_graph(&final_graph) {
        eprintln!("geospatial save_graph failed: file=assets/pipelines/modalities/geospatial/main.rs container={} stage=enriched error={e}", final_graph.graph_id);
        save_errors.push(format!("enriched: {e}"));
    }
    // 2026-12-18 (master prompt 0.13 B): the JUDGED pass of a stored graph. The build ran under a provisional id, so nothing above touched the stored graph; the rebuilt
    // graph is merged into the stored one under its own id (shared/graph_enrich.rs) and this returns. A creation persists as before.
    if let Some(existing) = into_graph_id {
        let built_as = final_graph.graph_id;
        final_graph.graph_id = existing;
        let judged = match serde_json::to_value(&final_graph) {
            Ok(rebuilt) => graph_enrich::finish("geospatial", existing, built_as, &rebuilt, |q| async move { zsei_query(q).await }).await,
            Err(e) => Err(format!("the rebuilt graph cannot be serialized: {e}")),
        };
        return match judged {
            // 2026-12-30 (W1.3c, Findings 13 and 14): the graph returned is the STORED one after the merge (not the rebuilt one wearing its id), and the merge report goes out in
            // `query_result`, where the host's enrichment worker records it. A stored graph that cannot be read back falls back to the rebuilt one, as before.
            Ok(report) => GeoModalityOutput { success: true, graph_id: Some(existing), graph: Some(executor.load_graph(existing).unwrap_or(final_graph)), query_result: Some(report), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() },
            Err(e) => GeoModalityOutput { success: false, graph_id: Some(existing), error: Some(format!("the judged pass of graph {existing} was NOT written: {e}")), ..Default::default() },
        };
    } else if let Err(e) = persist_geo_graph(&mut final_graph).await {
        eprintln!("geospatial persist: graph built but ZSEI persistence failed: {e}");
        // 2026-12-19 (master prompt 0.14: no fake success): the failure reaches the output's save_error, as every other crate's does (it was only printed)
        save_errors.push(format!("persist: {e}"));
    }
    GeoModalityOutput { success: true, graph_id: Some(final_graph.graph_id), graph: Some(final_graph), save_error: (!save_errors.is_empty()).then(|| save_errors.join("; ")), ..Default::default() }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN EXECUTION
// ─────────────────────────────────────────────────────────────────────────────

/// One terrain derivative of an ESRI ASCII grid or GeoTIFF. Positions stay in the grid's own units (no coordinates are converted or invented).
fn terrain_analysis(kind: &TerrainAnalysisType, params: &TerrainAnalysisParams) -> Result<serde_json::Value, String> {
    let Some(path) = params.dem_path.as_deref() else { return Err("no elevation grid was given (params.dem_path: an ESRI ASCII grid or an uncompressed GeoTIFF): no raster is returned".to_string()) };
    let projection = std::path::Path::new(path).with_extension("prj");
    let projection = std::fs::read_to_string(&projection).ok();
    if projection.as_deref().map_or(false, |p| p.contains("GEOGCS") && !p.contains("PROJCS")) { return Err("the grid is geographic (degrees): a projected grid in the elevation's unit is needed".to_string()); }
    // a GeoTIFF states its own placement and model type; every other path is read as an ESRI ASCII grid
    let is_tiff = std::path::Path::new(path).extension().and_then(|e| e.to_str()).map_or(false, |e| e.eq_ignore_ascii_case("tif") || e.eq_ignore_ascii_case("tiff"));
    let grid = if is_tiff {
        dem::parse_geotiff(&std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?)?
    } else {
        dem::parse_ascii_grid(&std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?)?
    };
    // 2026-12-03 (fork H): curvature, depression filling, watershed and viewshed on the same grid. A watershed's pour point and a viewshed's observer are
    // `observer_point`, read in the GRID's units (lon = x, lat = y), since the grid is projected.
    let z = if params.z_factor > 0.0 { params.z_factor as f64 } else { 1.0 };
    let raster = |name: &str, values: serde_json::Value| serde_json::json!({ "engine": name, "source": path, "ncols": grid.ncols, "nrows": grid.nrows, "cellsize": grid.cell, "x_corner": grid.x_corner, "y_corner": grid.y_corner, "values_north_row_first": values });
    let observer = || params.observer_point.as_ref().and_then(|p| grid.cell_at(p.lon, p.lat)).ok_or_else(|| "this analysis needs observer_point inside the grid (lon = x, lat = y in grid units)".to_string());
    match kind {
        TerrainAnalysisType::Curvature => return Ok(raster("native total curvature (Zevenbergen-Thorne terms)", serde_json::json!(dem::curvature(&grid, z)))),
        TerrainAnalysisType::HydrologicFill => return Ok(raster("native priority-flood depression fill", serde_json::json!(dem::fill_depressions(&grid)))),
        TerrainAnalysisType::WatershedDelineation => return Ok(raster("native D8 watershed on the filled grid", serde_json::json!(dem::watershed(&grid, observer()?)))),
        TerrainAnalysisType::Viewshed => return Ok(raster("native line-of-sight viewshed (flat earth, no refraction)", serde_json::json!(dem::viewshed(&grid, observer()?, params.observer_height_m as f64, params.max_distance_m.map(|m| m as f64))))),
        _ => {}
    }
    let measure = match kind {
        TerrainAnalysisType::Slope => dem::Measure::Slope,
        TerrainAnalysisType::Aspect => dem::Measure::Aspect,
        TerrainAnalysisType::Hillshade => {
            if !(params.sun_altitude_deg > 0.0) { return Err("hillshade needs the sun position (sun_azimuth_deg, sun_altitude_deg > 0)".to_string()); }
            dem::Measure::Hillshade { sun_azimuth_deg: params.sun_azimuth_deg as f64, sun_altitude_deg: params.sun_altitude_deg as f64 }
        }
        TerrainAnalysisType::TRI => dem::Measure::Tri,
        TerrainAnalysisType::TPI => dem::Measure::Tpi,
        TerrainAnalysisType::Roughness => dem::Measure::Roughness,
        _ => return Err("this terrain analysis is not native".to_string()),
    };
    let z_factor = if params.z_factor > 0.0 { params.z_factor as f64 } else { 1.0 };
    let values = dem::terrain_values(&grid, measure, z_factor);
    let known: Vec<f64> = values.iter().flatten().copied().collect();
    if known.is_empty() { return Err("no cell has a complete 3x3 neighbourhood of values".to_string()); }
    Ok(serde_json::json!({
        "engine": "native ESRI ASCII grid, 3x3 window", "source": path, "z_factor": z_factor,
        "ncols": grid.ncols, "nrows": grid.nrows, "cellsize": grid.cell, "x_corner": grid.x_corner, "y_corner": grid.y_corner,
        "units": if projection.is_some() { "grid units of the .prj beside the file" } else { "no .prj: the horizontal unit is taken to be the elevation unit" },
        "min": known.iter().copied().fold(f64::INFINITY, f64::min), "max": known.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        "mean": known.iter().sum::<f64>() / known.len() as f64, "cells_with_value": known.len(), "cells_without_value": values.len() - known.len(),
        "values_north_row_first": values
    }))
}

/// One call to a registered tool through the host's metered `/mcp/call` (internal token; the same pattern the audio / text pipelines use). Returns the tool's `output` object, or
/// the reason it could not be had (host unreachable, tool not registered / not running, tool-side failure) — never a substitute.
async fn geo_tool(tool: &str, input: serde_json::Value) -> Result<serde_json::Value, String> {
    let host = env::var("OZONE_HOST").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());
    let mut req = reqwest::Client::new().post(format!("{host}/mcp/call"));
    if let Ok(tok) = env::var("OZONE_INTERNAL_TOKEN") { if !tok.is_empty() { req = req.header("x-oz-internal", tok); } }
    let resp = req
        .json(&serde_json::json!({ "tool": tool, "agent": "pipeline:geospatial", "input": input, "context": { "source": "geospatial-modality" }, "session_token": "" }))
        .timeout(std::time::Duration::from_secs(60))
        .send().await.map_err(|e| format!("host unreachable: {e}"))?;
    let body: serde_json::Value = resp.json().await.map_err(|e| format!("bad reply: {e}"))?;
    if body.get("success").and_then(|s| s.as_bool()) != Some(true) {
        return Err(body.get("error").and_then(|e| e.as_str()).unwrap_or("the host refused or could not run the tool (is geospatial-mcp registered and running?)").to_string());
    }
    let out = body.get("output").map(|o| o.get("output").unwrap_or(o)).ok_or("no output")?;
    if out.get("success").and_then(|s| s.as_bool()) == Some(false) {
        return Err(out.get("error").and_then(|e| e.as_str()).unwrap_or("the tool failed").to_string());
    }
    Ok(out.clone())
}

/// Runs one action. 2026-12-03: typed results are ALSO placed in `analysis` (see `results_as_analysis`), the form `CreateGraph` reads.
pub async fn execute(input: GeoModalityAction) -> Result<GeoModalityOutput, String> {
    execute_action(input).await.map(results_as_analysis)
}

/// A SUCCESSFUL action that returned typed results and no `analysis` gets them copied, unchanged, into the matching analysis lists, so a caller can pass `analysis` on to
/// `CreateGraph`. Nothing is computed or filled in, an existing `analysis` is left alone, and no graph is created here.
fn results_as_analysis(mut out: GeoModalityOutput) -> GeoModalityOutput {
    if !out.success || out.analysis.is_some() { return out; }
    let mut a = GeoAnalysisResult::default();
    let mut any = false;
    if let Some(v) = out.geocoded.as_ref().filter(|v| !v.is_empty()) { a.geocoded_places.extend(v.iter().cloned()); any = true; }
    if let Some(v) = &out.route { a.routes.push(v.clone()); any = true; }
    if let Some(v) = &out.terrain_result { a.raster_layers.push(v.clone()); any = true; }
    if let Some(v) = &out.coverage_area { a.coverage_areas.push(v.clone()); any = true; }
    if any { out.analysis = Some(a); }
    out
}

/// Region adjacency from the boundaries as stated: two regions are neighbours when they share a vertex (parts of one feature are one
/// node, by name and feature properties). Boundaries that cross without a shared vertex are not found (the data is taken as noded).
fn region_topology(regions: &[GeoRegion]) -> GeoTopology {
    let mut node_of: Vec<usize> = Vec::with_capacity(regions.len());
    let mut ids: Vec<u64> = Vec::new();
    let mut keys: HashMap<String, usize> = HashMap::new();
    for r in regions {
        let mut props: Vec<String> = r.properties.iter().map(|(k, v)| format!("{k}={v}")).collect();
        props.sort();
        let key = if r.name.is_none() && props.is_empty() { format!("#{}", r.region_id) } else { format!("{:?}|{}", r.name, props.join(";")) };
        let n = *keys.entry(key).or_insert_with(|| { ids.push(r.region_id); ids.len() - 1 });
        node_of.push(n);
    }
    let mut at: HashMap<(u64, u64), std::collections::BTreeSet<usize>> = HashMap::new();
    for (r, &n) in regions.iter().zip(&node_of) {
        for p in r.polygon.exterior.iter().chain(r.polygon.holes.iter().flatten()) {
            at.entry((p.lon.to_bits(), p.lat.to_bits())).or_default().insert(n);
        }
    }
    let mut pairs = std::collections::BTreeSet::new();
    for set in at.values() {
        for &a in set { for &b in set { if a < b { pairs.insert((a, b)); } } }
    }
    let mut parent: Vec<usize> = (0..ids.len()).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize { while p[i] != i { p[i] = p[p[i]]; i = p[i]; } i }
    let mut cycles = false;
    for &(a, b) in &pairs {
        let (x, y) = (root(&mut parent, a), root(&mut parent, b));
        if x == y { cycles = true; } else { parent[x] = y; }
    }
    let components = (0..ids.len()).filter(|&i| root(&mut parent, i) == i).count();
    GeoTopology {
        node_count: ids.len() as u32,
        edge_count: pairs.len() as u32,
        connected_components: components as u32,
        has_cycles: cycles,
        adjacent: pairs.into_iter().map(|(a, b)| (ids[a], ids[b])).collect(),
        ..Default::default()
    }
}

async fn execute_action(input: GeoModalityAction) -> Result<GeoModalityOutput, String> {
    let executor = PipelineExecutor::new();

    match input {
        GeoModalityAction::GeoStudy { file_path } => {
            let d: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file_path).map_err(|e| format!("{file_path}: {e}"))?).map_err(|e| format!("{file_path}: not JSON: {e}"))?;
            let feats: Vec<serde_json::Value> = if d["type"] == "FeatureCollection" { d["features"].as_array().cloned().unwrap_or_default() } else { vec![d.clone()] };
            let pts = |v: &serde_json::Value| -> Vec<[f64; 2]> { v.as_array().map(|a| a.iter().filter_map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?])).collect()).unwrap_or_default() };
            let mut out = Vec::with_capacity(feats.len()); let mut fallbacks = 0usize;
            for f in &feats {
                let geom = if f["type"] == "Feature" { &f["geometry"] } else { f }; let props = &f["properties"];
                let name = ["NAME", "name", "ADMIN"].iter().find_map(|k| props.get(*k).and_then(|x| x.as_str())).unwrap_or("").to_string();
                let gt = geom["type"].as_str().unwrap_or("not stated").to_string();
                let polys: Vec<Vec<Vec<[f64; 2]>>> = match gt.as_str() { "Polygon" => vec![geom["coordinates"].as_array().map(|r| r.iter().map(|x| pts(x)).collect()).unwrap_or_default()], "MultiPolygon" => geom["coordinates"].as_array().map(|ps| ps.iter().map(|p| p.as_array().map(|r| r.iter().map(|x| pts(x)).collect()).unwrap_or_default()).collect()).unwrap_or_default(), _ => vec![] };
                let mut item = serde_json::json!({"name": name, "type": gt});
                if !polys.is_empty() {
                    let why: Vec<String> = polys.iter().filter_map(|p| geodesy::polygon_validity(p).err()).collect();
                    item["valid"] = serde_json::json!(why.is_empty()); if !why.is_empty() { item["why"] = serde_json::json!(why.join("; ")); }
                    let (mut area, mut per) = (0.0, 0.0);
                    for p in &polys { for (k, r) in p.iter().enumerate() { let a = geodesy::ring_area_m2(r).abs(); area += if k == 0 { a } else { -a }; per += geodesy::path_length_m(r, &mut fallbacks); } }
                    item["geodesic_area_km2"] = serde_json::json!((area / 1e6 * 10.0).round() / 10.0); item["perimeter_km"] = serde_json::json!((per / 1e3 * 10.0).round() / 10.0);
                    item["centroid"] = serde_json::json!(geodesy::centroid(&polys).map(|c| [(c[0] * 1e4).round() / 1e4, (c[1] * 1e4).round() / 1e4]));
                } else if gt == "LineString" || gt == "MultiLineString" {
                    let lines: Vec<Vec<[f64; 2]>> = if gt == "LineString" { vec![pts(&geom["coordinates"])] } else { geom["coordinates"].as_array().map(|ls| ls.iter().map(|l| pts(l)).collect()).unwrap_or_default() };
                    item["valid"] = serde_json::json!(lines.iter().all(|l| l.len() >= 2)); item["length_km"] = serde_json::json!(lines.iter().map(|l| geodesy::path_length_m(l, &mut fallbacks)).sum::<f64>() / 1e3);
                } else { item["valid"] = serde_json::json!(true); }
                out.push(item);
            }
            let invalid = out.iter().filter(|i| i["valid"] == false).count();
            Ok(GeoModalityOutput { success: true, geo_study: Some(serde_json::json!({"features": out, "invalid": invalid, "total": feats.len(), "vincenty_fallback_segments": fallbacks, "method": "area: WGS84 authalic sphere (equal-area latitude; great-circle edges in that space — differs slightly from ellipsoidal-geodesic edges on very long edges); length: Vincenty inverse (WGS84), non-converging segments on the authalic sphere (counted); validity: closure, ring size, self-intersection, holes in shell, crossing holes; centroid: planar lon/lat"})), ..Default::default() })
        }
        GeoModalityAction::LinkToModality { source_graph_id, target_graph_id, target_modality, relationship } => {
            match link_handler::link_bidirectional(&zsei_query, source_graph_id, target_graph_id).await {
                Ok(outcome) => Ok(GeoModalityOutput {
                    success: true,
                    link_result: Some(link_handler::link_result_json(source_graph_id, target_graph_id, &target_modality, &relationship, outcome)),
                    ..Default::default()
                }),
                Err(e) => Ok(GeoModalityOutput { success: false, error: Some(e), ..Default::default() }),
            }
        }
        GeoModalityAction::Analyze { data, extract_features, build_topology, compute_terrain, extract_routes } => {
            // HONESTY (doctrine audit 2026-11-04, R-FAB / docs/FABRICATED_OUTPUT_AUDIT_2026-11-04.md X3): this arm used to return `success: true` with an empty,
            // description-only analysis — a fake success that file_link then turned into a root-only graph. An analysis that did not run FAILS.
            // 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): WORKSPACE LINK PATH — GeoJSON (file or inline text) is READ NATIVELY into a real GeoAnalysisResult with the same
            // geodesy GeoStudy uses: Point / MultiPoint → locations; LineString / MultiLineString → routes (geodesic length, Vincenty with the counted haversine fallback);
            // Polygon / MultiPolygon → regions (geodesic area, perimeter, centroid; invalid rings are kept and their reason recorded). Every feature (no cap); feature
            // properties are carried. GPX, KML, KMZ, Shapefile (geographic CRS) and OSM XML are read natively (2026-11-27); OSM PBF keeps the honest refusal below until their readers exist.
            // every feature and route the file states is read whatever extract_features / extract_routes say; terrain needs elevation data,
            // which these vector sources do not carry: asked for, it is said not to have run
            let _ = (extract_features, extract_routes);
            // GPX and KML (XML) are converted to the same GeoJSON structure first (xml_geo_to_geojson) — only coordinates the file states; then one mapping for all.
            let gj: Option<serde_json::Value> = match &data {
                GeoDataSource::GeoJSON { file_path } => Some(serde_json::from_str(&std::fs::read_to_string(file_path).map_err(|e| format!("{file_path}: {e}"))?).map_err(|e| format!("GeoJSON is not JSON: {e}"))?),
                GeoDataSource::GeoJSONText { text } => Some(serde_json::from_str(text).map_err(|e| format!("GeoJSON is not JSON: {e}"))?),
                GeoDataSource::GPX { file_path } => Some(xml_geo_to_geojson(file_path, "gpx")?),
                GeoDataSource::KML { file_path } if file_path.to_lowercase().ends_with(".kml") => Some(xml_geo_to_geojson(file_path, "kml")?),
                // 2026-11-27: KMZ = a zip holding the KML (doc.kml by convention, else the first .kml member) — read natively, then the same KML mapping
                // 2026-11-27: ESRI Shapefile read natively (shp.rs). The measures are geodesic, so a projected / unrecognised / missing CRS is REFUSED with
                // the reason (a CRS transform is the recorded gap) — metres are never measured as degrees
                GeoDataSource::Shapefile { file_path, crs } => {
                    let mut fc = shp::read_shapefile(file_path)?;
                    let mut cs = fc["crs_status"].as_str().unwrap_or("missing").to_string();
                    // a CALLER-STATED geographic CRS counts only when the file has no .prj of its own (a stated fact, never a guess)
                    if cs == "missing" && crs.as_deref().map_or(false, |c| matches!(c.to_uppercase().as_str(), "EPSG:4326" | "WGS84" | "CRS84" | "OGC:CRS84")) { cs = "geographic".into(); }
                    // 2026-11-27: a PROJECTED .prj is now transformed to lon / lat natively (crs.rs: Transverse Mercator / UTM, Web Mercator, LCC on
                    // WGS 84 / GRS 1980); an unsupported projection or a datum needing a shift is refused with the reason
                    if cs == "projected" {
                        let wkt = fc["prj"].as_str().unwrap_or("").to_string();
                        let pj = crs::Proj::from_wkt(&wkt).map_err(|e| format!("{file_path}: projected CRS '{}' — {e}", wkt.chars().take(80).collect::<String>()))?;
                        crs::transform_feature_collection(&mut fc, &pj);
                        fc["crs_transform"] = serde_json::json!({"from": pj.name, "datum": pj.datum_note, "method": "native inverse projection (crs.rs)"});
                        cs = "geographic".into();
                    }
                    if cs != "geographic" { return Err(format!("{file_path}: the shapefile's CRS is {cs} ({}); geodesic measurement needs lon / lat — a CRS transform is not built yet (recorded gap), so nothing is measured rather than measured wrongly", fc["prj"].as_str().map(|w| w.chars().take(80).collect::<String>()).unwrap_or_else(|| "no .prj".into()))); }
                    Some(fc)
                }
                // 2026-12-14: WKT, delimited point tables and GeoPackage read natively (textgeo.rs)
                GeoDataSource::WKT { text, crs } => {
                    let (fc, srid) = textgeo::wkt_collection(text)?;
                    let stated = crs.clone().or_else(|| srid.map(|n| format!("EPSG:{n}")));
                    match stated.as_deref().map(str::to_uppercase).as_deref() {
                        Some("EPSG:4326" | "WGS84" | "CRS84" | "OGC:CRS84") => Some(fc),
                        Some(other) => return Err(format!("WKT in {other}: only longitude / latitude (EPSG:4326) is measured; nothing is transformed on a guess")),
                        None => return Err("WKT states no reference system: give `crs` (or SRID=4326; in the text)".to_string()),
                    }
                }
                // the named latitude / longitude columns are degrees (WGS 84)
                GeoDataSource::CSVPoints { file_path, lat_col, lon_col, alt_col, delimiter } => Some(textgeo::csv_points(&std::fs::read_to_string(file_path).map_err(|e| format!("{file_path}: {e}"))?, lat_col, lon_col, alt_col.as_deref(), *delimiter)?),
                GeoDataSource::GeoPackage { file_path, layers } => {
                    let (fc, srs) = textgeo::geopackage(file_path, layers)?;
                    if srs != 4326 { return Err(format!("{file_path}: reference system {srs}: only longitude / latitude (4326) is measured; nothing is transformed on a guess")); }
                    Some(fc)
                }
                // 2026-11-27: OSM XML read natively (osm.rs); PBF is stated as not read
                GeoDataSource::OSM { file_path, .. } if file_path.to_lowercase().ends_with(".osm") => Some(osm::read_osm_xml(file_path)?),
                GeoDataSource::KML { file_path } if file_path.to_lowercase().ends_with(".kmz") => Some(xml_geo_text_to_geojson(&kmz_kml_text(file_path)?, "kml", file_path)?),
                _ => None };
            if let Some(d) = gj {
                let feats: Vec<serde_json::Value> = match d["type"].as_str() { Some("FeatureCollection") => d["features"].as_array().cloned().unwrap_or_default(), Some("Feature") => vec![d.clone()], _ => vec![serde_json::json!({"type": "Feature", "geometry": d, "properties": {}})] };
                let pts = |v: &serde_json::Value| -> Vec<[f64; 2]> { v.as_array().map(|a| a.iter().filter_map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?])).collect()).unwrap_or_default() };
                let gp = |p: &[f64; 2]| GeoPoint { lon: p[0], lat: p[1], alt_m: None, crs: Some("EPSG:4326".into()) };
                let mut res = GeoAnalysisResult { analysis_id: executor.generate_id(), crs: "EPSG:4326 (GeoJSON RFC 7946)".into(), ..Default::default() };
                let (mut fallbacks, mut invalid) = (0usize, Vec::new()); let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
                for f in &feats {
                    let g = &f["geometry"]; let props: HashMap<String, serde_json::Value> = f["properties"].as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
                    let name = ["name", "NAME", "ADMIN", "title"].iter().find_map(|k| props.get(*k).and_then(|x| x.as_str())).map(|x| x.to_string());
                    let gt = g["type"].as_str().unwrap_or("");
                    let mut seen = |p: &[f64; 2]| { for k in 0..2 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); } };
                    match gt {
                        "Point" | "MultiPoint" => { let list = if gt == "Point" { pts(&serde_json::Value::Array(vec![g["coordinates"].clone()])) } else { pts(&g["coordinates"]) };
                            for p in list { seen(&p); res.locations.push(GeoLocation { location_id: executor.generate_id(), name: name.clone(), point: gp(&p), properties: props.clone(), ..Default::default() }); } }
                        "LineString" | "MultiLineString" => { let lines: Vec<Vec<[f64; 2]>> = if gt == "LineString" { vec![pts(&g["coordinates"])] } else { g["coordinates"].as_array().map(|a| a.iter().map(|x| pts(x)).collect()).unwrap_or_default() };
                            for l in lines { for p in &l { seen(p); } let len = geodesy::path_length_m(&l, &mut fallbacks);
                                res.routes.push(GeoRoute { route_id: executor.generate_id(), name: name.clone(), geometry: GeoLineString { points: l.iter().map(|p| gp(p)).collect(), length_m: len }, length_m: len, ..Default::default() }); } }
                        "Polygon" | "MultiPolygon" => { let polys: Vec<Vec<Vec<[f64; 2]>>> = if gt == "Polygon" { vec![g["coordinates"].as_array().map(|r| r.iter().map(|x| pts(x)).collect()).unwrap_or_default()] } else { g["coordinates"].as_array().map(|a| a.iter().map(|pp| pp.as_array().map(|r| r.iter().map(|x| pts(x)).collect()).unwrap_or_default()).collect()).unwrap_or_default() };
                            // the population the source states under its own column name belongs to the whole feature: it goes on its largest part
                            // only, so adding up the regions never counts it twice (2026-12-14: it was left empty)
                            let population = ["population", "POP_EST", "pop_est", "POPULATION"].iter().find_map(|k| props.get(*k).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))).filter(|v| *v >= 0.0).map(|v| v as u64);
                            let area_of = |pl: &Vec<Vec<[f64; 2]>>| pl.first().map(|r| geodesy::ring_area_m2(r).abs()).unwrap_or(0.0);
                            let largest = polys.iter().enumerate().max_by(|a, b| area_of(a.1).total_cmp(&area_of(b.1))).map(|x| x.0);
                            // call-site row 164 (2026-12-17): the parts of one multi-part feature say which feature they belong to; create_graph builds the feature node that owns them
                            let mut part_props = props.clone();
                            if polys.len() > 1 {
                                part_props.insert("ozone:feature".to_string(), serde_json::json!(format!("{}#{}", f["id"].as_str().unwrap_or(""), res.regions.len())));
                                part_props.insert("ozone:feature_parts".to_string(), serde_json::json!(polys.len()));
                            }
                            for (part, pl) in polys.iter().enumerate() { if pl.is_empty() { continue; } for p in &pl[0] { seen(p); }
                                if let Err(why) = geodesy::polygon_validity(pl) { invalid.push(format!("{}: {why}", name.clone().unwrap_or_else(|| "(unnamed)".into()))); }
                                let area = (geodesy::ring_area_m2(&pl[0]) - pl[1..].iter().map(|h| geodesy::ring_area_m2(h)).sum::<f64>()).abs();
                                let c = geodesy::centroid(&[pl.clone()]).map(|c| gp(&c)).unwrap_or_default();
                                res.regions.push(GeoRegion { region_id: executor.generate_id(), name: name.clone(), polygon: GeoPolygon { exterior: pl[0].iter().map(|p| gp(p)).collect(), holes: pl[1..].iter().map(|h| h.iter().map(|p| gp(p)).collect()).collect(), area_m2: area, perimeter_m: geodesy::path_length_m(&pl[0], &mut fallbacks) + pl[1..].iter().map(|h| geodesy::path_length_m(h, &mut fallbacks)).sum::<f64>(), centroid: c }, area_km2: area / 1e6, population: population.filter(|_| Some(part) == largest), properties: part_props.clone(), ..Default::default() }); } }
                        // 2026-11-27: a feature WITHOUT geometry (OSM way with nodes outside the extract, a membership-only relation, a null shape) is
                        // reported with its id, name and the reader's reason — it was folded into "type '' is not mapped"
                        "" => invalid.push(format!("{} ({}): no geometry — {}", f["id"].as_str().unwrap_or("(no id)"), name.clone().unwrap_or_else(|| "(unnamed)".into()), f["geometry_absent"].as_str().unwrap_or("the source gave none"))),
                        other => invalid.push(format!("geometry type '{other}' is not mapped (kept out, counted)")),
                    }
                }
                if build_topology && !res.regions.is_empty() {
                    res.topology = Some(region_topology(&res.regions));
                }
                if compute_terrain {
                    res.processing_notes.push("compute_terrain was asked for: not run, the source states no elevation raster".to_string());
                }
                res.feature_count = feats.len() as u64;
                if lo[0].is_finite() { res.bounding_box = GeoBoundingBox { min_lon: lo[0], min_lat: lo[1], max_lon: hi[0], max_lat: hi[1], min_alt: None, max_alt: None }; }
                res.source_description = format!("native GeoJSON read: {} features → {} locations, {} routes, {} regions; {} geodesic fallbacks (haversine where Vincenty did not converge); invalid / unmapped: {:?}", feats.len(), res.locations.len(), res.routes.len(), res.regions.len(), fallbacks, invalid);
                return Ok(GeoModalityOutput { success: true, analysis: Some(res), ..Default::default() });
            }
            // 2026-12-16: a netCDF file is READ (netcdf.rs) instead of refused: classic CDF-1 / 2 / 5 in full, netCDF-4 (HDF5) kept with the gap listed. The extent is the min / max of the file's own
            // 1-D lat / lon coordinate variables when it has them (absent otherwise). The requested variable, if the file lacks it, is named in the notes; every variable is read regardless.
            if let GeoDataSource::NetCDF { file_path, variable } = &data {
                return Ok(match std::fs::read(file_path) {
                    Ok(bytes) => match netcdf::read(&bytes) {
                        Ok(v) => {
                            let mut res = GeoAnalysisResult { analysis_id: executor.generate_id(), ..Default::default() };
                            let nv = v["variables"].as_array().map(|a| a.len()).unwrap_or(0);
                            res.source_description = format!("{}: {} variable(s), {} dimension(s), {} global attribute(s)", v["format"].as_str().unwrap_or("netCDF"), nv, v["dimensions"].as_array().map(|a| a.len()).unwrap_or(0), v["attributes"].as_array().map(|a| a.len()).unwrap_or(0));
                            if let Some((lo, la, hi_lo, hi_la)) = netcdf::extent(&v) { res.bounding_box = GeoBoundingBox { min_lon: lo, min_lat: la, max_lon: hi_lo, max_lat: hi_la, min_alt: None, max_alt: None }; }
                            else { res.processing_notes.push("no 1-D lat / lon coordinate variables: no extent is stated by the file, none is invented".to_string()); }
                            if !variable.is_empty() && !v["variables"].as_array().map_or(false, |a| a.iter().any(|x| x["name"] == variable.as_str())) { res.processing_notes.push(format!("the requested variable `{variable}` is not in the file")); }
                            res.processing_notes.extend(v["gaps"].as_array().into_iter().flatten().filter_map(|g| g.as_str().map(|s| format!("netCDF gap: {s}"))));
                            res.netcdf = Some(v);
                            GeoModalityOutput { success: true, analysis: Some(res), ..Default::default() }
                        }
                        Err(e) => GeoModalityOutput { success: false, error: Some(format!("{file_path}: {e}")), ..Default::default() },
                    },
                    Err(e) => GeoModalityOutput { success: false, error: Some(format!("{file_path}: {e}")), ..Default::default() },
                });
            }
            // SALVAGED 2026-11-26: the unreachable body behind this refusal held ONE real piece — this description of the received input — kept and reported in the error;
            // the rest of that body was a fabricated success (invented defaults / an empty analysis) and is not kept (verdict per block: docs/SALVAGE_LEDGER_2026-11-26.md).
            let source_description = match &data {
                GeoDataSource::GeoJSON { file_path } => format!("GeoJSON: {}", file_path),
                GeoDataSource::Shapefile { file_path, .. } => format!("Shapefile: {}", file_path),
                GeoDataSource::KML { file_path } => format!("KML: {}", file_path),
                GeoDataSource::GPX { file_path } => format!("GPX: {}", file_path),
                GeoDataSource::OSM { file_path, extract_features } => format!("OSM: {} features={:?}", file_path, extract_features),
                GeoDataSource::GeoTIFF { file_path, band_interpretation } => format!("GeoTIFF [{:?}]: {}", band_interpretation, file_path),
                GeoDataSource::DEM { file_path, .. } => format!("DEM: {}", file_path),
                GeoDataSource::WebMapService { url, layer, .. } => format!("WMS: {}/{}", url, layer),
                GeoDataSource::WebFeatureService { url, type_name, .. } => format!("WFS: {}/{}", url, type_name),
                GeoDataSource::GeoPackage { file_path, layers } => format!("GPKG: {} layers={:?}", file_path, layers),
                GeoDataSource::CSVPoints { file_path, .. } => format!("CSV points: {}", file_path),
                GeoDataSource::NetCDF { file_path, variable } => format!("NetCDF: {}/{}", file_path, variable),
                GeoDataSource::LiveGPS { endpoint, .. } => format!("Live GPS: {}", endpoint),
                GeoDataSource::GeoJSONText { text } => format!("GeoJSON (inline, {} bytes)", text.len()),
                GeoDataSource::WKT { text, .. } => format!("WKT (inline, {} bytes)", text.len()),
                GeoDataSource::MultiSource { sources, .. } => format!("MultiSource: {} sources", sources.len()),
            };
            return Ok(GeoModalityOutput { success: false, error: Some(format!("{} — received: {}", "geospatial analysis is not implemented: NO analysis was performed on the data source (the previous output was a description-only placeholder presented as a successful analysis and has been removed); register a geospatial analysis provider (geospatial-mcp) to enable it", source_description)), ..Default::default() });
        }

        GeoModalityAction::CreateGraph { analysis, project_id, spatial, judge: run_judge } => {
            Ok(create_graph_with(&executor, analysis, project_id, spatial.unwrap_or_default(), run_judge).await)
        }
        // 2026-12-18 (master prompt 0.13 B): the judged pass of a stored graph (see `enrich_graph`)
        GeoModalityAction::EnrichGraph { graph_id, judge } => enrich_graph(&executor, graph_id, judge).await,

        GeoModalityAction::UpdateGraph { graph_id, updates, project_id } => {
            // 2026-12-06 (register: an echo). The note said "N updates applied". `UpdateProperties` and `AddTrajectoryPoints` wrote
            // a version note and changed nothing; `AddFeature` kept a point and dropped a line, a polygon and every property of the
            // feature; `MoveLocation` moved the point and left the node's geometry attribute and text where they were; an update
            // to a node that is not in the graph was skipped in silence, and `RemoveFeature` removed nothing and said nothing.
            // Now every update is checked against the stored graph first and a batch is applied whole or not at all: an update
            // that cannot be applied is an error in the output naming its index and the reason, the graph is not saved, and nothing
            // is counted. A feature's properties are kept on its node as data (a `properties` field the node gained), its line or
            // polygon as the node's geometry attribute, and trajectory points are added to the track the node keeps. `project_id`
            // gives a path to an added node when the root of the graph has none.
            fn kind(u: &GeoUpdate) -> &'static str {
                match u {
                    GeoUpdate::AddFeature { .. } => "AddFeature",
                    GeoUpdate::RemoveFeature { .. } => "RemoveFeature",
                    GeoUpdate::MoveLocation { .. } => "MoveLocation",
                    GeoUpdate::UpdateProperties { .. } => "UpdateProperties",
                    GeoUpdate::AddTrajectoryPoints { .. } => "AddTrajectoryPoints",
                }
            }
            fn record(applied: &mut Vec<serde_json::Value>, i: usize, update: &str, node_id: u64, detail: String) {
                applied.push(serde_json::json!({ "index": i, "update": update, "node_id": node_id, "detail": detail }));
            }
            // a node's version moves up by one and the note says what changed
            fn bumped(n: &mut GeoGraphNode, text: String, now: &str) {
                n.version += 1;
                n.version_notes.push(VersionNote {
                    version: n.version, note: text, step_index: None, timestamp: now.to_string(), change_type: ChangeType::Updated,
                });
            }
            // the box a set of points spans (empty when there is none: the limits are left infinite)
            fn box_of(points: &[GeoPoint]) -> GeoBoundingBox {
                let mut b = GeoBoundingBox {
                    min_lon: f64::INFINITY, min_lat: f64::INFINITY, max_lon: f64::NEG_INFINITY, max_lat: f64::NEG_INFINITY,
                    min_alt: None, max_alt: None,
                };
                for p in points {
                    b.min_lon = b.min_lon.min(p.lon);
                    b.max_lon = b.max_lon.max(p.lon);
                    b.min_lat = b.min_lat.min(p.lat);
                    b.max_lat = b.max_lat.max(p.lat);
                    if let Some(a) = p.alt_m {
                        b.min_alt = Some(b.min_alt.map_or(a, |x: f64| x.min(a)));
                        b.max_alt = Some(b.max_alt.map_or(a, |x: f64| x.max(a)));
                    }
                }
                b
            }
            // the box that holds two boxes
            fn box_holding(a: GeoBoundingBox, b: GeoBoundingBox) -> GeoBoundingBox {
                GeoBoundingBox {
                    min_lon: a.min_lon.min(b.min_lon), max_lon: a.max_lon.max(b.max_lon),
                    min_lat: a.min_lat.min(b.min_lat), max_lat: a.max_lat.max(b.max_lat),
                    min_alt: match (a.min_alt, b.min_alt) { (Some(x), Some(y)) => Some(x.min(y)), (Some(x), None) => Some(x), (None, y) => y },
                    max_alt: match (a.max_alt, b.max_alt) { (Some(x), Some(y)) => Some(x.max(y)), (Some(x), None) => Some(x), (None, y) => y },
                }
            }
            // the length of a track in metres, point to point
            fn track_length_m(points: &[GeoPoint]) -> f64 {
                points.windows(2).map(|w| haversine_distance_m(&w[0], &w[1])).sum()
            }
            // Replaces the first "(lat,lon)" pair in `text` with a new one written to five decimals. None when the text has no such pair.
            fn replace_coordinate_pair(text: &str, lat: f64, lon: f64) -> Option<String> {
                for (i, ch) in text.char_indices() {
                    if ch != '(' {
                        continue;
                    }
                    let close = text[i..].find(')')?;
                    if let Some((a, b)) = text[i + 1..i + close].split_once(',') {
                        if a.trim().parse::<f64>().is_ok() && b.trim().parse::<f64>().is_ok() {
                            return Some(format!("{}({lat:.5},{lon:.5}){}", &text[..i], &text[i + close + 1..]));
                        }
                    }
                }
                None
            }
            // Replaces the first number in `text` at or after `from` with `value` written as a rounded integer. None when no number
            // stands there.
            fn replace_count_at(text: &str, from: usize, value: f64) -> Option<String> {
                let bytes = text.as_bytes();
                let mut i = from;
                while i < bytes.len() && (bytes[i] as char).is_whitespace() {
                    i += 1;
                }
                let start = i;
                while i < bytes.len() && matches!(bytes[i], b'0'..=b'9' | b'.' | b'-' | b'+') {
                    i += 1;
                }
                if i == start {
                    return None;
                }
                Some(format!("{}{value:.0}{}", &text[..start], &text[i..]))
            }
            // The name a feature's properties give it, else its id.
            fn feature_name(feature: &GeoFeatureGeneric) -> String {
                feature.properties.get("name").and_then(|v| v.as_str()).map(|s| s.to_string())
                    .unwrap_or_else(|| format!("#{}", feature.feature_id))
            }
            // What a feature's geometry type needs it to carry; the error says what is missing.
            fn geometry_carried(feature: &GeoFeatureGeneric) -> Result<&'static str, String> {
                match feature.geometry_type.as_str() {
                    "Point" if feature.point.is_some() => Ok("point"),
                    "LineString" if feature.line.is_some() => Ok("line"),
                    "Polygon" if feature.polygon.is_some() => Ok("polygon"),
                    "Point" | "LineString" | "Polygon" => Err(format!(
                        "feature {} states a {} geometry and carries no {}",
                        feature.feature_id, feature.geometry_type, feature.geometry_type.to_lowercase()
                    )),
                    other => Err(format!(
                        "feature {} has a {} geometry, which has no shape here (Point, LineString and Polygon do)",
                        feature.feature_id, other
                    )),
                }
            }

            if updates.is_empty() {
                return Ok(GeoModalityOutput {
                    success: true,
                    graph_id: Some(graph_id),
                    query_result: Some(serde_json::json!({
                        "updates": 0, "applied": 0, "not_applied": 0, "saved": false,
                        "reason": "no update was sent; the graph is unchanged",
                    })),
                    ..Default::default()
                });
            }

            let stored = executor.load_graph(graph_id)?;
            let mut errors: Vec<serde_json::Value> = Vec::new();
            for (i, update) in updates.iter().enumerate() {
                let nodes: &[GeoGraphNode] = &stored.nodes;
                let checked: Result<(), String> = (|| match update {
                    GeoUpdate::AddFeature { feature } => {
                        geometry_carried(feature)?;
                        if nodes.iter().any(|n| n.materialized_path.as_deref().map_or(false, |p| p.ends_with(&format!("/Feature/{}", feature.feature_id)))) {
                            return Err(format!("the graph already holds feature {} (looked up by the id in a node's path)", feature.feature_id));
                        }
                        Ok(())
                    }
                    GeoUpdate::RemoveFeature { feature_id } => match nodes.iter().find(|n| n.node_id == *feature_id) {
                        None => Err(format!("node {feature_id} is not in the graph")),
                        Some(_) => Ok(()),
                    },
                    GeoUpdate::MoveLocation { location_id, .. } => match nodes.iter().find(|n| n.node_id == *location_id) {
                        None => Err(format!("node {location_id} is not in the graph")),
                        Some(n) if n.point.is_none() => Err(format!("node {location_id} is {:?} and holds no point to move", n.node_type)),
                        Some(_) => Ok(()),
                    },
                    GeoUpdate::UpdateProperties { node_id, .. } => match nodes.iter().find(|n| n.node_id == *node_id) {
                        None => Err(format!("node {node_id} is not in the graph")),
                        Some(_) => Ok(()),
                    },
                    GeoUpdate::AddTrajectoryPoints { trajectory_id, points } => {
                        if points.is_empty() {
                            return Err("no point is given to add".to_string());
                        }
                        match nodes.iter().find(|n| n.node_id == *trajectory_id) {
                            None => Err(format!("node {trajectory_id} is not in the graph")),
                            Some(n) if !matches!(n.node_type, GeoNodeType::TrajectoryNode) => {
                                Err(format!("node {trajectory_id} is {:?}, not a trajectory", n.node_type))
                            }
                            Some(_) => Ok(()),
                        }
                    }
                })();
                if let Err(reason) = checked {
                    errors.push(serde_json::json!({ "index": i, "update": kind(update), "reason": reason }));
                }
            }
            if !errors.is_empty() {
                return Ok(GeoModalityOutput {
                    success: false,
                    error: Some(format!(
                        "UpdateGraph (graph {graph_id}): {} of {} updates cannot be applied; a batch is applied whole or not at all, so the graph is unchanged",
                        errors.len(), updates.len()
                    )),
                    graph_id: Some(graph_id),
                    query_result: Some(serde_json::json!({
                        "updates": updates.len(), "applied": 0, "not_applied": updates.len(), "saved": false, "errors": errors,
                    })),
                    ..Default::default()
                });
            }

            let mut graph = stored;
            let now = executor.now_iso8601();
            let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
            let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
            // the path a built graph gives a node: the root's path, else the path the project and graph ids make
            let prefix = graph.nodes.iter().find(|n| n.node_id == graph.root_node_id).and_then(|n| n.materialized_path.clone())
                .unwrap_or_else(|| format!("/Modalities/Geospatial/Project_{project_id}/Graph_{graph_id}"));
            let mut applied: Vec<serde_json::Value> = Vec::new();

            for (i, update) in updates.iter().enumerate() {
                match update {
                    GeoUpdate::AddFeature { feature } => {
                        let nid = next_nid;
                        next_nid += 1;
                        let ntype = match feature.geometry_type.as_str() {
                            "Polygon" => GeoNodeType::RegionNode,
                            "LineString" => GeoNodeType::RouteNode,
                            _ => GeoNodeType::LocationNode,
                        };
                        let name = feature_name(feature);
                        // the geometry as the node's attribute, in the GeoJSON shape a built graph writes
                        let (geometry, what) = match (&feature.point, &feature.line, &feature.polygon) {
                            (Some(p), _, _) => (serde_json::json!({"type": "Point", "coordinates": [p.lon, p.lat]}), format!("point ({:.5},{:.5})", p.lat, p.lon)),
                            (_, Some(l), _) => (serde_json::json!({"type": "LineString", "coordinates": l.points.iter().map(|p| vec![p.lon, p.lat]).collect::<Vec<_>>()}), format!("a line of {} points, {:.0} m", l.points.len(), l.length_m)),
                            (_, _, Some(poly)) => (serde_json::json!({"type": "Polygon", "coordinates": std::iter::once(&poly.exterior).chain(poly.holes.iter()).map(|ring| ring.iter().map(|p| vec![p.lon, p.lat]).collect::<Vec<_>>()).collect::<Vec<_>>()}), format!("a polygon of {} points and {} hole(s), {:.0} m²", poly.exterior.len(), poly.holes.len(), poly.area_m2)),
                            // refused above by `geometry_carried`: reached only if a feature carries no geometry at all
                            _ => (serde_json::Value::Null, "no geometry".to_string()),
                        };
                        let span = match (&feature.point, &feature.line, &feature.polygon) {
                            (_, Some(l), _) => box_of(&l.points),
                            (_, _, Some(poly)) => box_of(&poly.exterior),
                            (Some(p), _, _) => box_of(std::slice::from_ref(p)),
                            _ => box_of(&[]),
                        };
                        graph.nodes.push(GeoGraphNode {
                            node_id: nid, node_type: ntype,
                            content: format!("Added {}: {} ({})", feature.feature_type, name, feature.geometry_type),
                            point: feature.point.clone(),
                            bounding_box: Some(span),
                            area_km2: feature.polygon.as_ref().map(|poly| poly.area_m2 / 1_000_000.0),
                            length_m: feature.line.as_ref().map(|l| l.length_m),
                            name: Some(name.clone()),
                            materialized_path: Some(format!("{prefix}/Feature/{}", feature.feature_id)),
                            properties: feature.properties.clone(),
                            attributes: HashMap::from([("geometry".to_string(), geometry)]),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: {
                                let mut kw = vec![feature.feature_type.to_lowercase(), feature.geometry_type.to_lowercase()];
                                kw.extend(feature.properties.keys().map(|k| k.to_lowercase()));
                                kw
                            },
                            hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(GeoGraphEdge {
                            edge_id: next_eid, from_node: graph.root_node_id, to_node: nid,
                            edge_type: GeoEdgeType::Contains, weight: 1.0,
                            provenance: EdgeProvenance::DerivedFromPrompt, version: 1, ..Default::default()
                        });
                        next_eid += 1;
                        record(&mut applied, i, kind(update), nid, format!(
                            "{} '{}' ({}) added as node {nid} under the scene root {} with {what} and {} propert{} kept as data",
                            feature.feature_type, name, feature.geometry_type, graph.root_node_id, feature.properties.len(),
                            if feature.properties.len() == 1 { "y" } else { "ies" }
                        ));
                    }
                    GeoUpdate::RemoveFeature { feature_id } => {
                        graph.nodes.retain(|n| n.node_id != *feature_id);
                        let edges_before = graph.edges.len();
                        graph.edges.retain(|e| e.from_node != *feature_id && e.to_node != *feature_id);
                        record(&mut applied, i, kind(update), *feature_id,
                            format!("node removed with {} edge(s)", edges_before - graph.edges.len()));
                    }
                    GeoUpdate::MoveLocation { location_id, new_point } => {
                        let mut text = "its text states no coordinate pair".to_string();
                        let mut attr = "its geometry attribute is not a point and was left as it was".to_string();
                        if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == *location_id) {
                            n.point = Some(new_point.clone());
                            if let Some(g) = n.attributes.get_mut("geometry") {
                                if g.get("type").and_then(|t| t.as_str()) == Some("Point") {
                                    *g = serde_json::json!({"type": "Point", "coordinates": [new_point.lon, new_point.lat]});
                                    attr = "its point geometry attribute follows".to_string();
                                }
                            }
                            if let Some(rewritten) = replace_coordinate_pair(&n.content, new_point.lat, new_point.lon) {
                                n.content = rewritten;
                                text = "the coordinate pair in its text was rewritten".to_string();
                            }
                            bumped(n, format!("Location moved to ({:.5},{:.5})", new_point.lat, new_point.lon), &now);
                        }
                        record(&mut applied, i, kind(update), *location_id,
                            format!("point = ({:.5},{:.5}); {text}; {attr}", new_point.lat, new_point.lon));
                    }
                    GeoUpdate::UpdateProperties { node_id, properties } => {
                        // each key replaces the value the node held and is added when it held none
                        let mut changed: Vec<String> = properties.keys().cloned().collect();
                        changed.sort_unstable();
                        if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == *node_id) {
                            for (k, v) in properties {
                                n.properties.insert(k.clone(), v.clone());
                            }
                            bumped(n, format!("Properties set: {}", changed.join(", ")), &now);
                        }
                        record(&mut applied, i, kind(update), *node_id, format!("{} propert{} set on the node as data: {}", changed.len(), if changed.len() == 1 { "y" } else { "ies" }, changed.join(", ")));
                    }
                    GeoUpdate::AddTrajectoryPoints { trajectory_id, points } => {
                        let mut how = String::new();
                        if let Some(n) = graph.nodes.iter_mut().find(|n| n.node_id == *trajectory_id) {
                            // the track the node keeps: its coordinates and its timestamps
                            let mut track: Vec<GeoPoint> = n.attributes.get("geometry")
                                .and_then(|g| g.get("coordinates"))
                                .and_then(|c| c.as_array())
                                .map(|cs| cs.iter().filter_map(|c| Some(GeoPoint { lon: c.get(0)?.as_f64()?, lat: c.get(1)?.as_f64()?, alt_m: None, crs: None })).collect())
                                .unwrap_or_default();
                            let mut stamps: Vec<f64> = n.attributes.get("timestamps")
                                .and_then(|t| t.as_array())
                                .map(|ts| ts.iter().filter_map(|t| t.as_f64()).collect())
                                .unwrap_or_default();
                            let kept = track.len();
                            // the metres from the last point kept to the first added, then between the added points
                            let mut added_m = track.last().map(|last| haversine_distance_m(last, &points[0].point)).unwrap_or(0.0);
                            added_m += track_length_m(&points.iter().map(|p| p.point.clone()).collect::<Vec<_>>());
                            for tp in points {
                                track.push(tp.point.clone());
                                stamps.push(tp.timestamp);
                            }
                            let span = box_of(&track);
                            n.bounding_box = Some(match n.bounding_box.clone() { Some(b) => box_holding(b, span), None => span });
                            n.length_m = Some(n.length_m.unwrap_or(0.0) + added_m);
                            n.attributes.insert("geometry".to_string(), serde_json::json!({"type": "LineString", "coordinates": track.iter().map(|p| vec![p.lon, p.lat]).collect::<Vec<_>>()}));
                            n.attributes.insert("timestamps".to_string(), serde_json::json!(stamps));
                            // `pts=` and `dist=` in the node's text follow
                            let mut text = Vec::new();
                            if let Some(at) = n.content.find("pts=") {
                                if let Some(step) = replace_count_at(&n.content, at + 4, track.len() as f64) {
                                    n.content = step;
                                    text.push("pts=");
                                }
                            }
                            if let Some(at) = n.content.find("dist=") {
                                if let Some(step) = replace_count_at(&n.content, at + 5, n.length_m.unwrap_or(0.0)) {
                                    n.content = step;
                                    text.push("dist=");
                                }
                            }
                            bumped(n, format!("{} trajectory points added: the track holds {}", points.len(), track.len()), &now);
                            how = format!(
                                "the track the node keeps went from {kept} to {} points (+{:.0} m, total {:.0} m); its box follows{}",
                                track.len(), added_m, n.length_m.unwrap_or(0.0),
                                if text.is_empty() { String::new() } else { format!("; {} in its text follow", text.join(", ")) }
                            );
                        }
                        record(&mut applied, i, kind(update), *trajectory_id, format!("{} point(s) added; {how}", points.len()));
                    }
                }
            }

            graph.version += 1;
            graph.updated_at = now.clone();
            graph.state = GraphStateType::Updated;
            graph.version_notes.push(VersionNote {
                version: graph.version,
                note: format!("{} geospatial updates applied", updates.len()),
                step_index: None, timestamp: now, change_type: ChangeType::Updated,
            });
            executor.save_graph(&graph)?;
            Ok(GeoModalityOutput {
                success: true,
                graph_id: Some(graph_id),
                graph: Some(graph),
                query_result: Some(serde_json::json!({
                    "updates": updates.len(), "applied": updates.len(), "not_applied": 0, "saved": true, "each": applied,
                })),
                ..Default::default()
            })
        }

        GeoModalityAction::ExtractPlaceReferences { text } => {
            let refs = executor.extract_place_references_from_text_llm(&text).await;
            Ok(GeoModalityOutput { success: true, place_references: Some(refs.into_iter().map(|(n, t, _, _)| serde_json::json!({ "name": n, "type": t })).collect()), ..Default::default() })
        }
        GeoModalityAction::GeocodeReferences { text, project_id } => {
            let refs = executor.extract_place_references_from_text_llm(&text).await;
            let names: std::collections::BTreeSet<String> = refs.into_iter().map(|r| r.0).filter(|n| !n.trim().is_empty()).collect();
            if names.is_empty() { return Ok(GeoModalityOutput { success: false, error: Some("no place reference was found in the text: nothing to geocode".into()), ..Default::default() }); }
            let mut places: Vec<GeocodedPlace> = Vec::new();
            let mut notes: Vec<String> = Vec::new();
            for name in &names {
                // 2026-12-25 (W1.3e): the passage the reference was read from (its first sentence in the text, up to 400 characters), kept on each result
                let bounds = |c: char| ".!?\n".contains(c);
                let at = text.to_lowercase().find(&name.to_lowercase()).filter(|i| text.is_char_boundary(*i)).or_else(|| text.find(name.as_str()));
                let context = at.map(|at| {
                    let start = text[..at].rfind(bounds).map(|i| i + 1).unwrap_or(0);
                    let end = text[at..].find(bounds).map(|i| at + i).unwrap_or(text.len());
                    prefix_chars_safe(text[start..end].trim(), 400).to_string()
                });
                // every result the tool returns is kept: choosing among them would be a judgement nobody has made
                match geo_tool("geo_search", serde_json::json!({ "query": name })).await {
                    Err(e) => return Ok(GeoModalityOutput { success: false, error: Some(format!("GeocodeReferences: the geocoder tool is unavailable ({e}); positions are never guessed by a model")), ..Default::default() }),
                    Ok(out) => {
                        let before = places.len();
                        for v in out.get("results").and_then(|r| r.as_array()).cloned().unwrap_or_default() {
                            let (Some(lat), Some(lon)) = (v["lat"].as_f64(), v["lon"].as_f64()) else { notes.push(format!("{name}: a result without coordinates was not placed")); continue };
                            places.push(GeocodedPlace { place_id: executor.generate_id(), query: name.clone(), point: GeoPoint { lat, lon, ..Default::default() }, display_name: v["display_name"].as_str().unwrap_or("").to_string(), address: GeoAddress::default(), place_type: v["type"].as_str().map(String::from).unwrap_or_default(), importance: None, bounding_box: None, context: context.clone() });
                        }
                        if places.len() == before { notes.push(format!("{name}: the geocoder returned no place")); }
                    }
                }
            }
            if places.is_empty() { return Ok(GeoModalityOutput { success: false, error: Some(format!("no place was geocoded: {}", notes.join("; "))), ..Default::default() }); }
            let analysis = GeoAnalysisResult { analysis_id: executor.generate_id(), source_description: format!("place references geocoded: {}", names.into_iter().collect::<Vec<_>>().join(", ")), geocoded_places: places, data_sources: vec!["geospatial-mcp geo_search (Nominatim)".to_string()], processing_notes: notes, ..Default::default() };
            Ok(create_graph(&executor, analysis, project_id).await)
        }

        GeoModalityAction::Geocode { query, limit } => {
            // 2026-12-01 (doctrine: positions come from a REAL geocoder, never a model's guess): was a zero-shot prompt asking the model for coordinates. NOW the registered
            // geospatial-mcp `geo_search` (Nominatim) through the host's metered `/mcp/call`. No fallback: an unreachable / unregistered tool is reported, not guessed around.
            match geo_tool("geo_search", serde_json::json!({ "query": query })).await {
                Err(e) => Ok(GeoModalityOutput { success: false, error: Some(format!("Geocode: the geocoder tool is unavailable ({e}); positions are never guessed by a model")), ..Default::default() }),
                Ok(out) => {
                    let results: Vec<GeocodedPlace> = out.get("results").and_then(|r| r.as_array()).cloned().unwrap_or_default().into_iter().take(limit.max(1) as usize).filter_map(|v| {
                        Some(GeocodedPlace {
                            place_id: executor.generate_id(),
                            query: query.clone(),
                            point: GeoPoint { lat: v["lat"].as_f64()?, lon: v["lon"].as_f64()?, ..Default::default() },
                            display_name: v["display_name"].as_str().unwrap_or("").to_string(),
                            address: GeoAddress::default(),
                            place_type: v["type"].as_str().map(String::from).unwrap_or_default(),
                            importance: None,
                            bounding_box: None,
                            context: None,
                        })
                    }).collect();
                    Ok(GeoModalityOutput { success: true, geocoded: Some(results), ..Default::default() })
                }
            }
        }

        GeoModalityAction::ReverseGeocode { lat, lon, radius_m: _ } => {
            // 2026-12-01: was a zero-shot prompt (the model "knowing" what is at a coordinate). NOW geospatial-mcp `geo_reverse` (Nominatim), same host route, no fallback.
            // The tool has no radius: it answers for the point itself (the action's `radius_m` is not used).
            match geo_tool("geo_reverse", serde_json::json!({ "lat": lat, "lon": lon })).await {
                Err(e) => Ok(GeoModalityOutput { success: false, error: Some(format!("ReverseGeocode: the geocoder tool is unavailable ({e}); a place is never guessed by a model")), ..Default::default() }),
                Ok(out) => {
                    let a = &out["address"];
                    let pick = |keys: &[&str]| keys.iter().find_map(|k| a.get(*k).and_then(|x| x.as_str())).map(String::from);
                    let place = GeocodedPlace {
                        place_id: executor.generate_id(),
                        query: format!("{:.6},{:.6}", lat, lon),
                        point: GeoPoint { lat, lon, ..Default::default() },
                        display_name: out["display_name"].as_str().unwrap_or("").to_string(),
                        address: GeoAddress {
                            street: pick(&["road", "pedestrian", "footway"]),
                            house_number: pick(&["house_number"]),
                            city: pick(&["city", "town", "village", "municipality"]),
                            state: pick(&["state", "region"]),
                            country: pick(&["country"]),
                            postal_code: pick(&["postcode"]),
                            country_code: pick(&["country_code"]),
                        },
                        place_type: String::new(),
                        importance: None,
                        bounding_box: None,
                        context: None,
                    };
                    Ok(GeoModalityOutput { success: true, geocoded: Some(vec![place]), ..Default::default() })
                }
            }
        }

        GeoModalityAction::ComputeRoute { graph_id, waypoints, mode, options, judge } => {
            let graph = executor.load_graph(graph_id)?;
            if waypoints.len() < 2 { return Ok(GeoModalityOutput { success: false, error: Some("Need ≥2 waypoints".into()), ..Default::default() }); }

            // 2026-12-25 (master prompt 0.14, W1.3e): a waypoint was snapped to its single NEAREST node with a point, of any kind, and no judge saw it. The candidates are the
            // nodes the routable network joins (the ends of a `ConnectsTo` edge) within twice the distance of the nearest one. With `judge` each is asked at `geo:route_snap`
            // and the nearest confirmed one is the snap; without it the nearest one is, and the result says so.
            let mut notes: Vec<String> = Vec::new();
            let on_network: std::collections::HashSet<u64> = graph.edges.iter().filter(|e| matches!(e.edge_type, GeoEdgeType::ConnectsTo)).flat_map(|e| [e.from_node, e.to_node]).collect();
            let ex = &executor;
            let ask = |p: String| async move { ex.llm_zero_shot(&p, 20).await };
            let mut snaps: Vec<Option<u64>> = Vec::new();
            let mut snap_rows: Vec<serde_json::Value> = Vec::new();
            for (wi, wp) in waypoints.iter().enumerate() {
                let mut candidates: Vec<(u64, f64, String)> = graph.nodes.iter()
                    .filter(|n| on_network.contains(&n.node_id))
                    .filter_map(|n| n.point.as_ref().map(|p| (n.node_id, haversine_distance_m(p, wp), n.content.clone())))
                    .collect();
                candidates.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
                let Some(&(nearest_id, nearest, _)) = candidates.first() else {
                    snaps.push(None);
                    snap_rows.push(serde_json::json!({ "waypoint": wi, "lat": wp.lat, "lon": wp.lon, "candidates": [], "note": "no node of the routable network has a point" }));
                    continue;
                };
                let mut rows: Vec<serde_json::Value> = Vec::new();
                let mut confirmed: Vec<(u64, f64)> = Vec::new();
                for (nid, d, content) in candidates.iter().filter(|(_, d, _)| *d <= nearest * 2.0) {
                    let mut row = serde_json::json!({ "node_id": nid, "distance_m": d, "node": content, "chosen": false });
                    if judge {
                        let q = format!("A route is to pass through the waypoint lat {:.6}, lon {:.6}. The nearest node of the routable network is {:.0} m away; this node is {:.0} m away: {}. Is this the node of the network that the waypoint joins (the right place for the route to pass)?", wp.lat, wp.lon, nearest, d, content);
                        let yes = judge::confirm(ask, &q, true).await;
                        row["judged"] = serde_json::json!(yes);
                        row["judgement"] = judge::verdict_record("geo:route_snap", "a node of the routable network within twice the distance of the nearest one to the waypoint", &q, yes);
                        if yes { confirmed.push((*nid, *d)); }
                    }
                    rows.push(row);
                }
                let chosen = if judge { confirmed.iter().min_by(|a, b| a.1.total_cmp(&b.1)).map(|(n, _)| *n).or(Some(nearest_id)) } else { Some(nearest_id) };
                if judge && confirmed.is_empty() { notes.push(format!("waypoint {}: no candidate node was confirmed as its snap; the nearest one is used, {:.0} m away", wi + 1, nearest)); }
                if !judge { notes.push(format!("waypoint {}: snapped to the nearest node of the routable network, {:.0} m away (not judged: the call did not ask for the judge)", wi + 1, nearest)); }
                if let Some(c) = chosen { if let Some(r) = rows.iter_mut().find(|r| r["node_id"].as_u64() == Some(c)) { r["chosen"] = serde_json::json!(true); } }
                snaps.push(chosen);
                snap_rows.push(serde_json::json!({ "waypoint": wi, "lat": wp.lat, "lon": wp.lon, "candidates": rows }));
            }

            let mut full_route_pts: Vec<GeoPoint> = Vec::new();
            let mut total_length = 0.0f64;

            for (si, segment) in waypoints.windows(2).enumerate() {
                let (from_nid, to_nid) = (snaps[si], snaps[si + 1]);
                let direct_dist = haversine_distance_m(&segment[0], &segment[1]);

                full_route_pts.push(segment[0].clone());
                let mut followed = false;
                if let (Some(fn_id), Some(tn_id)) = (from_nid, to_nid) {
                    if let Some(path_nodes) = PipelineExecutor::dijkstra_shortest_path(&graph.nodes, &graph.edges, fn_id, tn_id) {
                        followed = true;
                        for nid in &path_nodes {
                            if let Some(n) = graph.nodes.iter().find(|n| n.node_id == *nid) {
                                if let Some(ref pt) = n.point { full_route_pts.push(pt.clone()); }
                            }
                        }
                    }
                }

                if !followed && !matches!(mode, RoutingMode::Aviation | RoutingMode::Maritime) {
                    notes.push(format!("no path along `ConnectsTo` edges between two waypoints: that leg is the great circle ({direct_dist:.0} m), not a {mode:?} route"));
                }
            }
            full_route_pts.push(waypoints.last().unwrap().clone());
            total_length += full_route_pts.windows(2).map(|w| haversine_distance_m(&w[0], &w[1])).sum::<f64>(); // along the route

            let route = GeoRoute {
                route_id: executor.generate_id(),
                name: Some(format!("{:?} route", mode)),
                route_type: match mode {
                    RoutingMode::Driving | RoutingMode::Truck => RouteType::Road,
                    RoutingMode::Walking => RouteType::Footway,
                    RoutingMode::Cycling => RouteType::Cycleway,
                    RoutingMode::Maritime => RouteType::Waterway,
                    RoutingMode::Aviation => RouteType::AirCorridor,
                    _ => RouteType::Road,
                },
                geometry: GeoLineString { points: full_route_pts.clone(), length_m: total_length },
                waypoints: waypoints.clone(),
                length_m: total_length,
                duration_sec: Some({
                    let speed = match mode { RoutingMode::Walking => 1.4, RoutingMode::Cycling => 4.0, _ => 13.9 };
                    notes.push(format!("duration assumes {speed} m/s for {mode:?}: no speed is stated by the request or the graph"));
                    total_length / speed
                }),
                ..Default::default()
            };
            Ok(GeoModalityOutput { success: true, route: Some(route), notes,
                query_result: Some(serde_json::json!({ "snaps": snap_rows, "judge": judge, "routable_edges": "ConnectsTo", "options_read": "none: the call's `options` is not read by this action" })),
                ..Default::default() })
        }

        GeoModalityAction::SpatialQuery { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let matching_ids: Vec<u64> = match query {
                SpatialQueryType::WithinBBox { bbox } => {
                    graph.nodes.iter()
                        .filter(|n| n.point.as_ref().map(|p| bbox.contains(p)).unwrap_or(false))
                        .map(|n| n.node_id).collect()
                }
                SpatialQueryType::WithinRadius { center, radius_m } => {
                    graph.nodes.iter()
                        .filter(|n| n.point.as_ref().map(|p| haversine_distance_m(p, &center) <= radius_m).unwrap_or(false))
                        .map(|n| n.node_id).collect()
                }
                SpatialQueryType::NearestN { point, n, feature_type } => {
                    let mut with_dist: Vec<(u64, f64)> = graph.nodes.iter()
                        .filter(|node| {
                            feature_type.as_ref().map(|ft| node.content.to_lowercase().contains(&ft.to_lowercase())).unwrap_or(true)
                        })
                        .filter_map(|node| node.point.as_ref().map(|p| (node.node_id, haversine_distance_m(p, &point))))
                        .collect();
                    with_dist.sort_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    with_dist.into_iter().take(n as usize).map(|(id, _)| id).collect()
                }
                SpatialQueryType::WithinPolygon { polygon } => {
                    graph.nodes.iter()
                        .filter(|n| n.point.as_ref().map(|p| point_in_polygon(p, &polygon.exterior)).unwrap_or(false))
                        .map(|n| n.node_id).collect()
                }
                SpatialQueryType::ContainsPoint { point } => {
                    graph.nodes.iter()
                        .filter(|n| {
                            // Check if this is a region node with a polygon; compare bounding box as proxy
                            n.bounding_box.as_ref().map(|bb| bb.contains(&point)).unwrap_or(false)
                        })
                        .map(|n| n.node_id).collect()
                }
                SpatialQueryType::Intersects { geometry } => {
                    // Check bounding box overlap as proxy for intersection
                    let q_bbox = GeoBoundingBox {
                        min_lon: geometry.exterior.iter().map(|p| p.lon).fold(f64::INFINITY, f64::min),
                        min_lat: geometry.exterior.iter().map(|p| p.lat).fold(f64::INFINITY, f64::min),
                        max_lon: geometry.exterior.iter().map(|p| p.lon).fold(f64::NEG_INFINITY, f64::max),
                        max_lat: geometry.exterior.iter().map(|p| p.lat).fold(f64::NEG_INFINITY, f64::max),
                        ..Default::default()
                    };
                    graph.nodes.iter().filter(|n| {
                        n.bounding_box.as_ref().map(|bb| {
                            bb.min_lon < q_bbox.max_lon && bb.max_lon > q_bbox.min_lon
                                && bb.min_lat < q_bbox.max_lat && bb.max_lat > q_bbox.min_lat
                        }).unwrap_or(false)
                    }).map(|n| n.node_id).collect()
                }
            };
            Ok(GeoModalityOutput { success: true, spatial_results: Some(matching_ids), ..Default::default() })
        }

        GeoModalityAction::TransformCoordinates { points, from_crs, to_crs } => {
            // 2026-11-27: REAL now for projected → geographic (crs.rs inverse projections): from = EPSG 3857 / WGS 84 UTM 326xx / 327xx or a PROJCS WKT,
            // to = EPSG:4326 / WGS84. A projected point carries x in `lon` and y in `lat` (stated). Every other pair (forward projection, datum shifts)
            // is refused with the reason — coordinates are never relabelled as transformed (the R-FAB fault).
            let to_ok = matches!(to_crs.trim().to_uppercase().as_str(), "EPSG:4326" | "WGS84" | "CRS84" | "OGC:CRS84" | "4326");
            if !to_ok { return Ok(GeoModalityOutput { success: false, error: Some(format!("TransformCoordinates to '{to_crs}' is not built (only projected → EPSG:4326 is) — nothing was transformed")), ..Default::default() }); }
            let pj = match crs::Proj::from_code_or_wkt(&from_crs) { Ok(p) => p, Err(e) => return Ok(GeoModalityOutput { success: false, error: Some(format!("TransformCoordinates from '{from_crs}': {e}")), ..Default::default() }) };
            let transformed = points.into_iter().map(|mut p| { let (lon, lat) = pj.inverse(p.lon, p.lat); p.lon = lon; p.lat = lat; p.crs = Some("EPSG:4326".into()); p }).collect();
            Ok(GeoModalityOutput { success: true, transformed_points: Some(transformed), ..Default::default() })
        }

        // 2026-12-03: computed from a stated elevation grid (`params.dem_path`). Without one it still fails — nothing is invented (the 2026-11-27 refusal's rule).
        GeoModalityAction::TerrainAnalysis { graph_id, analysis_type, params } => {
            let _ = graph_id;
            let result = terrain_analysis(&analysis_type, &params);
            Ok(match result {
                Ok(v) => GeoModalityOutput { success: true, query_result: Some(v), ..Default::default() },
                Err(e) => GeoModalityOutput { success: false, error: Some(format!("TerrainAnalysis {analysis_type:?}: {e}")), ..Default::default() },
            })
        }

        GeoModalityAction::CoverageAnalysis { graph_id, origin, mode, time_minutes, distance_m } => {
            let graph = executor.load_graph(graph_id)?;
            let speed_ms: f64 = match mode {
                RoutingMode::Walking => 1.4,
                RoutingMode::Cycling => 4.0,
                RoutingMode::Driving => 13.9,
                _ => 10.0,
            };
            // 2026-11-27: only a STATED distance gives an honest result — a straight-line (geodesic-radius) buffer, labelled as such. A time limit needs a road /
            // path network and speeds (the old arm assumed 1.4 / 4.0 / 13.9 / 10 m/s and drew a circle), and no limit at all used an invented 5000 m: both refused.
            let _ = speed_ms;
            let limit_dist_m: f64 = match (distance_m, time_minutes) {
                (Some(d), _) => d as f64,
                (None, Some(_)) => return Ok(GeoModalityOutput { success: false, error: Some("CoverageAnalysis by TIME needs a routing network and measured speeds, which are not built — no isochrone is returned (the old arm drew a circle from assumed speeds)".into()), ..Default::default() }),
                (None, None) => return Ok(GeoModalityOutput { success: false, error: Some("CoverageAnalysis needs a distance_m (or a time with a routing network); no limit is invented (the old default was 5000 m)".into()), ..Default::default() }),
            };

            // Build approximate circular polygon (16-point approximation)
            let n_sides = 16;
            let exterior: Vec<GeoPoint> = (0..=n_sides).map(|i| {
                let angle = 2.0 * std::f64::consts::PI * i as f64 / n_sides as f64;
                let dlat = limit_dist_m * angle.cos() / 111_320.0;
                let dlon = limit_dist_m * angle.sin() / (111_320.0 * origin.lat.to_radians().cos());
                GeoPoint { lat: origin.lat + dlat, lon: origin.lon + dlon, ..Default::default() }
            }).collect();
            let area_m2 = polygon_area_m2(&exterior);

            let cov = CoverageArea {
                coverage_id: executor.generate_id(),
                origin: origin.clone(),
                polygon: GeoPolygon { exterior: exterior.clone(), holes: vec![], area_m2, perimeter_m: 2.0 * std::f64::consts::PI * limit_dist_m, centroid: origin.clone() },
                coverage_type: CoverageType::Isodistance,   // 2026-11-27: always a distance buffer now (time-based is refused)
                reachable_area_km2: area_m2 / 1e6,
                time_or_distance_limit: limit_dist_m,
                unit: "meters".into(),
                mode: format!("{:?} — STRAIGHT-LINE buffer of the stated distance (no network; 16-vertex polygon, local flat-earth offsets)", mode),
            };
            Ok(GeoModalityOutput { success: true, coverage_area: Some(cov), ..Default::default() })
        }

        GeoModalityAction::Overlay { graph_id_a, graph_id_b, operation, project_id } => {
            // 2026-11-27: this arm was a FAKE SUCCESS — it loaded both graphs and then created an EMPTY graph ("merge all nodes" was never done) for every
            // operation. Polygon overlay (union / intersection / difference) is not built, so nothing is created.
            let _ = (executor.load_graph(graph_id_a)?, executor.load_graph(graph_id_b)?, project_id);
            Ok(GeoModalityOutput { success: false, error: Some(format!("Overlay {:?} of graphs {graph_id_a} and {graph_id_b}: polygon overlay is not built — no graph was created (the old arm created an empty one)", operation)), ..Default::default() })
        }

        GeoModalityAction::TemporalChange { before_graph_id, after_graph_id, change_type } => {
            // 2026-11-26 (fake-success audit): this computed a node-COUNT difference, discarded it and returned success with nothing.
            // Now a real feature-level diff: features are matched by a STABLE identity — (node type, name) when named, otherwise identical
            // coordinates — never by "nearest" guessing. Matched pairs report geodesic movement and area / length / elevation deltas;
            // unmatched features are reported as added / removed; features with no stable identity are listed as unmatched (not guessed).
            // `change_type` other than Unknown keeps only features whose region / poi / route type names that kind (stated rule).
            let before = executor.load_graph(before_graph_id)?;
            let after = executor.load_graph(after_graph_id)?;
            Ok(GeoModalityOutput { success: true, query_result: Some(temporal_change(&before.nodes, &after.nodes, &change_type)), ..Default::default() })
        }

        GeoModalityAction::BuildSpatialIndex { graph_id, index_type } => {
            // 2026-11-26 (fake-success audit): returned success with no index. Now a real uniform GRID index over every node's point (or its
            // bounding-box centre): the cell size is DERIVED from the data (extent / ceil(sqrt(n)) per axis, so about one feature per cell on
            // average) — no invented constant. RTree / Quadtree / Hilbert / KDTree are not built natively: refused by name.
            let graph = executor.load_graph(graph_id)?;
            match index_type {
                GeoIndexType::Grid => Ok(GeoModalityOutput { success: true, graph_id: Some(graph_id), query_result: Some(grid_index(&graph.nodes)), ..Default::default() }),
                other => Ok(GeoModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("{other:?} index is not built natively; Grid is (index_type: \"Grid\")")), ..Default::default() }),
            }
        }

        GeoModalityAction::QueryGraph { graph_id, query } => {
            let graph = executor.load_graph(graph_id)?;
            let result = match query {
                GeoGraphQuery::NodeDetail { node_id } => {
                    let node = graph.nodes.iter().find(|n| n.node_id == node_id);
                    let incoming: Vec<_> = graph.edges.iter().filter(|e| e.to_node == node_id).collect();
                    let outgoing: Vec<_> = graph.edges.iter().filter(|e| e.from_node == node_id).collect();
                    serde_json::json!({ "node": node, "incoming": incoming, "outgoing": outgoing })
                }
                GeoGraphQuery::FeaturesInBBox { bbox } => {
                    let features: Vec<_> = graph.nodes.iter().filter(|n| n.point.as_ref().map(|p| bbox.contains(p)).unwrap_or(false)).collect();
                    serde_json::json!({ "features": features, "count": features.len() })
                }
                GeoGraphQuery::NearestFeatures { point, radius_m } => {
                    let mut with_dist: Vec<_> = graph.nodes.iter()
                        .filter_map(|n| n.point.as_ref().map(|p| (n, haversine_distance_m(p, &point))))
                        .filter(|(_, d)| *d <= radius_m)
                        .collect();
                    with_dist.sort_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let nearest: Vec<_> = with_dist.iter().map(|(n, d)|   /* 2026-11-26: every node within the radius (the 20 cap removed) */ serde_json::json!({"node": n, "distance_m": d})).collect();
                    serde_json::json!({ "nearest": nearest })
                }
                GeoGraphQuery::RegionsByType { region_type } => {
                    let rs: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, GeoNodeType::RegionNode) && n.region_type.as_deref().map(|t| t.to_lowercase() == region_type.to_lowercase()).unwrap_or(false)).collect();
                    serde_json::json!({ "regions": rs })
                }
                GeoGraphQuery::RoutesBetween { from_node_id, to_node_id } => {
                    let path = PipelineExecutor::dijkstra_shortest_path(&graph.nodes, &graph.edges, from_node_id, to_node_id);
                    serde_json::json!({ "path_node_ids": path })
                }
                GeoGraphQuery::POIsOfType { poi_type } => {
                    let pois: Vec<_> = graph.nodes.iter().filter(|n| matches!(n.node_type, GeoNodeType::POINode) && n.poi_type.as_deref().map(|t| t.to_lowercase().contains(&poi_type.to_lowercase())).unwrap_or(false)).collect();
                    serde_json::json!({ "pois": pois })
                }
                GeoGraphQuery::TrajectoriesInRegion { region_node_id } => {
                    let trajs: Vec<_> = graph.edges.iter().filter(|e| e.to_node == region_node_id && matches!(e.edge_type, GeoEdgeType::TrajectoryPassesThrough)).map(|e| e.from_node).collect();
                    serde_json::json!({ "trajectory_node_ids": trajs })
                }
                GeoGraphQuery::CrossModalLinks { node_id } => {
                    let links: Vec<_> = graph.edges.iter().filter(|e| (e.from_node == node_id || e.to_node == node_id) && matches!(e.edge_type, GeoEdgeType::DescribedByText | GeoEdgeType::Anchors3DScene | GeoEdgeType::AnchorDepthCloud | GeoEdgeType::OverlaysRadarCoverage | GeoEdgeType::OverlaysSonarBathymetry | GeoEdgeType::OverlaysEMCoverage | GeoEdgeType::AnchorIMUTrajectory | GeoEdgeType::ContainsEmitter | GeoEdgeType::NavigationAreaFor)).collect();
                    serde_json::json!({ "cross_modal_links": links })
                }
                GeoGraphQuery::AdminHierarchy { location_node_id } => {
                    let path: Vec<_> = {
                        let mut hierarchy = Vec::new();
                        let mut current = location_node_id;
                        for _ in 0..10 {
                            let parent = graph.edges.iter().find(|e| e.from_node == current && matches!(e.edge_type, GeoEdgeType::AdministrativePartOf));
                            if let Some(edge) = parent { hierarchy.push(edge.to_node); current = edge.to_node; }
                            else { break; }
                        }
                        hierarchy
                    };
                    serde_json::json!({ "admin_hierarchy_node_ids": path })
                }
                GeoGraphQuery::AGIActivity => serde_json::json!({ "is_active": serde_json::Value::Null, "basis": "no in-progress operation is tracked; these are the graph's own records", "state": format!("{:?}", graph.state), "version": graph.version, "updated_at": graph.updated_at, "latest_change": graph.version_notes.last().map(|n| n.note.clone()) }),
                GeoGraphQuery::AllNodes => serde_json::json!({ "nodes": graph.nodes }),
                GeoGraphQuery::AllEdges => serde_json::json!({ "edges": graph.edges }),
            };
            Ok(GeoModalityOutput { success: true, query_result: Some(result), ..Default::default() })
        }

        GeoModalityAction::GetGraph { graph_id } => {
            let graph = executor.load_graph(graph_id)?;
            Ok(GeoModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        GeoModalityAction::TriggerSemanticHook { graph_id, hook } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            match hook {
                // 2026-12-13 (register BUILD 2d): a new graph gets the same validated inference; a repeat run adds no edge or record twice
                GeoSemanticHook::OnGraphCreated | GeoSemanticHook::OnInferRelationships => {
                    let (new_edges, zs) = executor.infer_geographic_relationships_validated(&graph.nodes).await;
                    for r in zs.accepted { if !graph.zero_shot_relations.contains(&r) { graph.zero_shot_relations.push(r); } }
                    for r in zs.rejected { if !graph.zero_shot_rejected.contains(&r) { graph.zero_shot_rejected.push(r); } }
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                    for (from, to, etype, reason) in new_edges {
                        if valid.contains(&from) && valid.contains(&to) && from != to && !graph.edges.iter().any(|e| e.from_node == from && e.to_node == to && format!("{:?}", e.edge_type) == format!("{:?}", etype)) {
                            graph.edges.push(GeoGraphEdge { edge_id: next_eid, from_node: from, to_node: to, edge_type: etype, weight: 1.0, provenance: EdgeProvenance::DerivedFromHook, version: 1, properties: { let mut p = HashMap::new(); p.insert("reason".into(), serde_json::json!(reason)); p }, ..Default::default() });
                            next_eid += 1;
                        }
                    }
                    graph.state = GraphStateType::SemanticEnriched;
                }
                GeoSemanticHook::OnEdgeCompletion => {
                    let valid: std::collections::HashSet<u64> = graph.nodes.iter().map(|n| n.node_id).collect();
                    graph.edges.retain(|e| valid.contains(&e.from_node) && valid.contains(&e.to_node));
                }
                GeoSemanticHook::OnCrossModalityLink { target_modality, target_graph_id } => {
                    let linked = link_handler::link_bidirectional(&zsei_query, graph_id, target_graph_id).await.map(|_| ());
                    if let Err(e) = linked {
                        return Ok(GeoModalityOutput { success: false, graph_id: Some(graph_id), error: Some(format!("cross-modal link to {} graph {} was not written: {e}", target_modality, target_graph_id)), ..Default::default() });
                    }
                    graph.state = GraphStateType::CrossLinked;
                    graph.version += 1;
                    graph.version_notes.push(VersionNote { version: graph.version, note: format!("Cross-linked to {} (graph {})", target_modality, target_graph_id), step_index: None, timestamp: now.clone(), change_type: ChangeType::CrossLinked });
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(GeoModalityOutput { success: true, graph_id: Some(graph_id), graph: Some(graph), ..Default::default() })
        }

        GeoModalityAction::ExportProduct { graph_id, format } => {
            // 2026-11-27: REAL writers for GeoJSON, CSV points, GPX and KML from the stored graph (full geometry is kept on the nodes since 2026-11-27;
            // a node without stored geometry is written as its point, or listed as not exportable — never a bbox posing as a shape). Files go to
            // <data>/exports/ (durable), not /tmp. Other formats are refused with the reason (no file claimed that was not written).
            let graph = executor.load_graph(graph_id)?;
            let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
            let geom_of = |n: &GeoGraphNode| -> Option<serde_json::Value> { n.attributes.get("geometry").cloned().or_else(|| n.point.as_ref().map(|p| serde_json::json!({"type": "Point", "coordinates": [p.lon, p.lat]}))) };
            let mut skipped: Vec<u64> = Vec::new();
            let (ext, body) = match &format {
                GeoExportFormat::GeoJSON => {
                    let feats: Vec<serde_json::Value> = graph.nodes.iter().filter_map(|n| match geom_of(n) { Some(g) => Some(serde_json::json!({"type": "Feature", "id": n.node_id, "geometry": g,
                        "properties": {"node_type": format!("{:?}", n.node_type), "name": n.name, "content": n.content, "area_km2": n.area_km2, "length_m": n.length_m, "elevation_m": n.elevation_m, "region_type": n.region_type, "route_type": n.route_type, "poi_type": n.poi_type}})), None => { skipped.push(n.node_id); None } }).collect();
                    ("geojson", serde_json::to_string_pretty(&serde_json::json!({"type": "FeatureCollection", "features": feats})).map_err(|e| e.to_string())?)
                }
                GeoExportFormat::CSV_Points => {
                    let q = |t: &str| format!("\"{}\"", t.replace('"', "\"\""));
                    let mut out = String::from("node_id,node_type,name,lon,lat,elevation_m\n");
                    for n in &graph.nodes { match &n.point { Some(p) => out.push_str(&format!("{},{},{},{},{},{}\n", n.node_id, q(&format!("{:?}", n.node_type)), q(n.name.as_deref().unwrap_or("")), p.lon, p.lat, n.elevation_m.map(|e| e.to_string()).unwrap_or_default())), None => skipped.push(n.node_id) } }
                    ("csv", out)
                }
                GeoExportFormat::GPX_Route => {
                    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gpx version=\"1.1\" creator=\"Ozone-Studio geospatial\" xmlns=\"http://www.topografix.com/GPX/1/1\">\n");
                    for n in &graph.nodes {
                        match (n.attributes.get("geometry"), &n.point) {
                            (Some(g), _) if g["type"] == "LineString" => {
                                let ts = n.attributes.get("timestamps").and_then(|t| t.as_array()).cloned().unwrap_or_default();
                                out.push_str(&format!("  <trk><name>{}</name><trkseg>\n", esc(n.name.as_deref().unwrap_or(&n.content))));
                                for (k, c) in g["coordinates"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                                    let time = ts.get(k).and_then(|t| t.as_f64()).and_then(|t| chrono::DateTime::from_timestamp(t as i64, ((t.fract()) * 1e9) as u32)).map(|d| format!("<time>{}</time>", d.to_rfc3339())).unwrap_or_default();
                                    out.push_str(&format!("    <trkpt lat=\"{}\" lon=\"{}\">{}</trkpt>\n", c[1], c[0], time));
                                }
                                out.push_str("  </trkseg></trk>\n");
                            }
                            (None, Some(p)) => out.push_str(&format!("  <wpt lat=\"{}\" lon=\"{}\"><name>{}</name></wpt>\n", p.lat, p.lon, esc(n.name.as_deref().unwrap_or(&n.content)))),
                            _ => skipped.push(n.node_id),   // polygons have no GPX form (stated)
                        }
                    }
                    out.push_str("</gpx>\n"); ("gpx", out)
                }
                GeoExportFormat::KML => {
                    let coords = |a: &serde_json::Value| a.as_array().map(|v| v.iter().map(|c| format!("{},{}", c[0], c[1])).collect::<Vec<_>>().join(" ")).unwrap_or_default();
                    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<kml xmlns=\"http://www.opengis.net/kml/2.2\"><Document>\n");
                    for n in &graph.nodes {
                        let Some(g) = geom_of(n) else { skipped.push(n.node_id); continue };
                        let shape = match g["type"].as_str() {
                            Some("Point") => format!("<Point><coordinates>{},{}</coordinates></Point>", g["coordinates"][0], g["coordinates"][1]),
                            Some("LineString") => format!("<LineString><coordinates>{}</coordinates></LineString>", coords(&g["coordinates"])),
                            Some("Polygon") => { let rings = g["coordinates"].as_array().cloned().unwrap_or_default();
                                let mut s = format!("<Polygon><outerBoundaryIs><LinearRing><coordinates>{}</coordinates></LinearRing></outerBoundaryIs>", rings.first().map(|r| coords(r)).unwrap_or_default());
                                for h in rings.iter().skip(1) { s.push_str(&format!("<innerBoundaryIs><LinearRing><coordinates>{}</coordinates></LinearRing></innerBoundaryIs>", coords(h))); }
                                s + "</Polygon>" }
                            _ => { skipped.push(n.node_id); continue }
                        };
                        out.push_str(&format!("  <Placemark><name>{}</name><description>{}</description>{}</Placemark>\n", esc(n.name.as_deref().unwrap_or("")), esc(&n.content), shape));
                    }
                    out.push_str("</Document></kml>\n"); ("kml", out)
                }
                other => return Ok(GeoModalityOutput { success: false, error: Some(format!("export to {:?} is not built (GeoJSON, CSV points, GPX and KML are) — no file was written", other)), ..Default::default() }),
            };
            let dir = std::path::Path::new(&std::env::var("OZONE_ZSEI_DATA_DIR").unwrap_or_else(|_| "zsei_data".to_string())).join("exports");
            std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            let path = dir.join(format!("geo_{graph_id}.{ext}"));
            std::fs::write(&path, body).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut out = GeoModalityOutput { success: true, export_path: Some(path.to_string_lossy().to_string()), ..Default::default() };
            if !skipped.is_empty() { out.error = Some(format!("{} node(s) had no exportable geometry for this format and are not in the file: {:?}", skipped.len(), skipped)); }
            Ok(out)
        }

        GeoModalityAction::StreamToUI { graph_id, .. } => {

            // 2026-11-26 (fake-success audit): this returned success without streaming anything. Now the stored graph's every node and edge is

            // sent to the UI through the host's node-event bridge (shared/stream_ui.rs); failures are counted in the result, never hidden.

            let graph = executor.load_graph(graph_id)?;

            let value = serde_json::to_value(&graph).map_err(|e| e.to_string())?;

            match stream_ui::stream_graph("geospatial", &value, "").await {

                Ok(r) => {

                    let ok = r.get("failed").and_then(|f| f.as_u64()) == Some(0);

                    Ok(GeoModalityOutput { success: ok, graph_id: Some(graph_id), error: if ok { None } else { Some(format!("stream incomplete: {}", r)) }, query_result: Some(r), ..Default::default() })

                }

                Err(e) => Ok(GeoModalityOutput { success: false, graph_id: Some(graph_id), error: Some(e), ..Default::default() }),

            }

        }

        GeoModalityAction::HeadlessProcess { graph_id, operations } => {
            let mut graph = executor.load_graph(graph_id)?;
            let now = executor.now_iso8601();
            let mut not_done: Vec<String> = Vec::new(); // 2026-11-26: ops that did nothing are reported, never counted as success
            for op in operations {
                match op {
                    GeoHeadlessOp::BuildRoutingGraph => { not_done.push("BuildRoutingGraph: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    GeoHeadlessOp::ComputeAllElevationProfiles => { not_done.push("ComputeAllElevationProfiles: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    GeoHeadlessOp::RebuildSpatialIndex { index_type } => { let _ = (&index_type,); not_done.push("RebuildSpatialIndex: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    GeoHeadlessOp::CrossOverlayWith { other_graph_id, operation } => {
                        let mut next_nid = graph.nodes.iter().map(|n| n.node_id).max().unwrap_or(0) + 1;
                        let mut next_eid = graph.edges.iter().map(|e| e.edge_id).max().unwrap_or(0) + 1;
                        // Add cross-modal overlay reference node
                        graph.nodes.push(GeoGraphNode {
                            node_id: next_nid, node_type: GeoNodeType::CrossModalOverlayNode,
                            content: format!("Overlay {:?} with graph {}", operation, other_graph_id),
                            materialized_path: Some(format!("/Modalities/Geospatial/Project_{}/Graph_{}/Overlay/{}", graph.project_id, graph.graph_id, other_graph_id)),
                            provisional: false, provisional_status: ProvisionalStatus::Validated, version: 1,
                            keywords: vec!["overlay".into(), format!("{:?}", operation).to_lowercase()],
                            hotness_score: 0.0, ..Default::default()
                        });
                        graph.edges.push(GeoGraphEdge {
                            edge_id: next_eid, from_node: graph.root_node_id, to_node: next_nid,
                            edge_type: GeoEdgeType::Contains, weight: 1.0,
                            provenance: EdgeProvenance::DerivedFromCrossModal, version: 1,
                            properties: {
                                let mut p = HashMap::new();
                                p.insert("other_graph_id".into(), serde_json::json!(other_graph_id));
                                p.insert("operation".into(), serde_json::json!(format!("{:?}", operation)));
                                p
                            },
                            ..Default::default()
                        });
                        graph.version += 1;
                    }
                    GeoHeadlessOp::ExportLayer { layer_type, format, path } => { let _ = (&layer_type, &format, &path,); not_done.push("ExportLayer: not done: the stored graph holds RESULTS, not the source data this needs (the previous body only wrote a version note claiming the work)".to_string()); }
                    GeoHeadlessOp::AnnotateFromText { text_node_ids } => { let _ = (&text_node_ids,); not_done.push("AnnotateFromText: not done: a cross-modal / derived link needs evidence-based matching against the other graph; the previous body wrote a SELF-edge on every node of a type asserting the relationship without checking anything (unverified claim; removed 2026-11-26)".to_string()); }
                }
            }
            graph.updated_at = now;
            executor.save_graph(&graph)?;
            Ok(GeoModalityOutput { success: not_done.is_empty(), error: if not_done.is_empty() { None } else { Some(not_done.join("; ")) }, graph_id: Some(graph.graph_id), graph: Some(graph), ..Default::default() })
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// MAIN
// ─────────────────────────────────────────────────────────────────────────────

fn main() {
    // graph-first editing, shared by every modality (shared/source_graph.rs)
    if source_graph::intercept_judged("geospatial", source_graph::record_starts, judge::confirm_blocking) {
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
        eprintln!("Usage: geospatial_sensing --input '<json>'");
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
    // RAW-DATA DESIGN LADDER (2026-10-16): an `Analyze` call with no `data`
    // field at all is a text-only mention with nothing real to analyze (the
    // orchestrator detected this modality in prompt text, no attached data
    // file) — a deliberate honest refusal here, not an accidental
    // type-mismatch parse error. A call that DOES include `data` but with a
    // malformed/unrecognized shape still falls through to the normal parse
    // error below, since that's a real, reportable input problem, not "no
    // data provided."
    if let Ok(probe) = serde_json::from_str::<serde_json::Value>(&input_json) {
        if probe.get("type").and_then(|t| t.as_str()) == Some("Analyze") && probe.get("data").is_none() {
            println!("{}", serde_json::json!({"success": false, "error": "No raw geospatial data provided — this call appears to be a text-only mention with no attached data file; real geospatial analysis requires an actual data file"}));
            std::process::exit(1);
        }
    }
    let input: GeoModalityAction = match serde_json::from_str(&input_json) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", serde_json::json!({"success": false, "error": format!("Parse error: {}", e)}));
            std::process::exit(1);
        }
    };
    let rt = tokio::runtime::Runtime::new().expect("Tokio runtime");
    match rt.block_on(execute(input)) {
        Ok(o) => println!(
            "{}",
            serde_json::to_string(&o)
                .unwrap_or_else(|_| r#"{"success":false,"error":"serialize"}"#.into())
        ),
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

/// 2026-11-26 (EDITED, compiles, unit tests pass 2026-12-14): GPX / KML → a GeoJSON FeatureCollection (shared/xml.rs), so the native Analyze mapping handles them like GeoJSON.
/// GPX: <wpt lat lon> → Point; <rte>/<rtept> → LineString; <trk>/<trkseg>/<trkpt> → one LineString per segment; names from <name>, elevations kept as the 3rd
/// coordinate. KML: every <Placemark> (at any depth) → one feature per Point / LineString / Polygon it contains (MultiGeometry expanded), coordinates parsed from the
/// "lon,lat[,alt]" text; polygons take outerBoundaryIs + innerBoundaryIs rings. KMZ (zipped) is not read here. Nothing is invented: an element without coordinates is skipped and counted.
/// 2026-11-27: the KML text inside a KMZ (zip): `doc.kml` when present, else the first `.kml` member; the member list is named on failure.
fn kmz_kml_text(path: &str) -> Result<String, String> {
    use std::io::Read;
    let f = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("{path}: not a readable KMZ (zip): {e}"))?;
    let names: Vec<String> = (0..z.len()).filter_map(|i| z.by_index(i).ok().map(|m| m.name().to_string())).collect();
    let pick = names.iter().find(|n| n.eq_ignore_ascii_case("doc.kml")).or_else(|| names.iter().find(|n| n.to_lowercase().ends_with(".kml"))).cloned()
        .ok_or_else(|| format!("{path}: the KMZ holds no .kml member (members: {})", names.join(", ")))?;
    let mut s = String::new();
    z.by_name(&pick).map_err(|e| format!("{path}: {pick}: {e}"))?.read_to_string(&mut s).map_err(|e| format!("{path}: {pick}: {e}"))?;
    Ok(s)
}

fn xml_geo_to_geojson(path: &str, kind: &str) -> Result<serde_json::Value, String> {
    xml_geo_text_to_geojson(&std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?, kind, path)
}

fn xml_geo_text_to_geojson(text: &str, kind: &str, path: &str) -> Result<serde_json::Value, String> {
    let root = xml::parse_xml(text).map_err(|e| format!("{path}: {e}"))?;
    let mut feats: Vec<serde_json::Value> = Vec::new(); let mut skipped = 0usize;
    let name_of = |e: &xml::El| e.child("name").map(|n| n.text.clone());
    if kind == "gpx" {
        let ll = |e: &xml::El| -> Option<Vec<f64>> { let (la, lo) = (e.attr("lat")?.trim().parse::<f64>().ok()?, e.attr("lon")?.trim().parse::<f64>().ok()?); let mut v = vec![lo, la]; if let Some(z) = e.child("ele").and_then(|z| z.text.trim().parse::<f64>().ok()) { v.push(z); } Some(v) };
        for w in root.all("wpt") { match ll(w) { Some(c) => feats.push(serde_json::json!({"type": "Feature", "geometry": {"type": "Point", "coordinates": c}, "properties": {"name": name_of(w), "gpx": "wpt"}})), None => skipped += 1 } }
        let short = |what: &str, name: Option<String>, n: usize| serde_json::json!({"type": "Feature", "geometry": null, "properties": {"name": name}, "geometry_absent": format!("GPX {what} with {n} readable point(s): a line needs two")});
        for r in root.all("rte") { let c: Vec<Vec<f64>> = r.all("rtept").filter_map(|p| ll(p)).collect(); if c.len() >= 2 { feats.push(serde_json::json!({"type": "Feature", "geometry": {"type": "LineString", "coordinates": c}, "properties": {"name": name_of(r), "gpx": "rte"}})) } else { feats.push(short("route", name_of(r), c.len())) } }
        for t in root.all("trk") { for (k, sgm) in t.all("trkseg").enumerate() { let c: Vec<Vec<f64>> = sgm.all("trkpt").filter_map(|p| ll(p)).collect(); if c.len() >= 2 { feats.push(serde_json::json!({"type": "Feature", "geometry": {"type": "LineString", "coordinates": c}, "properties": {"name": name_of(t), "gpx": "trk", "segment": k}})); } else { skipped += 1; feats.push(short("track segment", name_of(t), c.len())) } } }
    } else {
        let coords = |e: &xml::El| -> Vec<Vec<f64>> { e.child("coordinates").map(|c| c.text.split_whitespace().filter_map(|t| { let v: Vec<f64> = t.split(',').filter_map(|x| x.parse::<f64>().ok()).collect(); if v.len() >= 2 { Some(v) } else { None } }).collect()).unwrap_or_default() };
        let mut pms = Vec::new(); root.descendants("Placemark", &mut pms);
        for pm in pms {
            let nm = name_of(pm);
            let before = (feats.len(), skipped);
            let (mut pts, mut lines, mut polys) = (Vec::new(), Vec::new(), Vec::new()); pm.descendants("Point", &mut pts); pm.descendants("LineString", &mut lines); pm.descendants("Polygon", &mut polys);
            for p in pts { match coords(p).into_iter().next() { Some(c) => feats.push(serde_json::json!({"type": "Feature", "geometry": {"type": "Point", "coordinates": c}, "properties": {"name": nm}})), None => skipped += 1 } }
            for l in lines { let c = coords(l); if c.len() >= 2 { feats.push(serde_json::json!({"type": "Feature", "geometry": {"type": "LineString", "coordinates": c}, "properties": {"name": nm}})); } else { skipped += 1; } }
            for pg in polys {
                let ring = |b: &xml::El| -> Vec<Vec<f64>> { let mut lr = Vec::new(); b.descendants("LinearRing", &mut lr); lr.first().map(|r| coords(r)).unwrap_or_default() };
                let outer = pg.child("outerBoundaryIs").map(|b| ring(b)).unwrap_or_default();
                if outer.len() < 4 { skipped += 1; continue; }
                let mut rings = vec![outer]; for ib in pg.all("innerBoundaryIs") { let r = ring(ib); if r.len() >= 4 { rings.push(r); } }
                feats.push(serde_json::json!({"type": "Feature", "geometry": {"type": "Polygon", "coordinates": rings}, "properties": {"name": nm}}));
            }
            // a placemark that yields nothing, or only part of what it holds, is named with the reason (never silently absent)
            let lost = skipped - before.1;
            if lost > 0 { feats.push(serde_json::json!({"type": "Feature", "geometry": null, "properties": {"name": nm}, "geometry_absent": format!("{lost} of this placemark's geometries have too few coordinates")})); }
            else if feats.len() == before.0 { feats.push(serde_json::json!({"type": "Feature", "geometry": null, "properties": {"name": nm}, "geometry_absent": "the placemark holds no Point, LineString or Polygon"})); }
        }
        // a GroundOverlay states where an image lies: its LatLonBox (north / south / east / west) or its four-corner LatLonQuad is a polygon on the globe (as OGR reads it).
        // The rotation the box states is kept as a property, not applied; the image reference is kept too. An overlay with neither is named as not geographic.
        let mut overlays = Vec::new(); root.descendants("GroundOverlay", &mut overlays);
        let mut unplaced: Vec<String> = Vec::new();
        for o in overlays {
            let edge = |k: &str| o.child("LatLonBox").and_then(|b| b.child(k)).and_then(|v| v.text.trim().parse::<f64>().ok());
            let props = serde_json::json!({"name": name_of(o), "kml": "GroundOverlay", "image": o.child("Icon").and_then(|i| i.child("href")).map(|h| h.text.trim().to_string()),
                "rotation_deg": o.child("LatLonBox").and_then(|b| b.child("rotation")).and_then(|v| v.text.trim().parse::<f64>().ok())});
            let mut quad = Vec::new(); o.descendants("LatLonQuad", &mut quad);
            if let (Some(n), Some(so), Some(e), Some(w)) = (edge("north"), edge("south"), edge("east"), edge("west")) {
                feats.push(serde_json::json!({"type": "Feature", "geometry": {"type": "Polygon", "coordinates": [[[w, so], [e, so], [e, n], [w, n], [w, so]]]}, "properties": props}));
            } else if let Some(c) = quad.first().map(|q| coords(q)).filter(|c| c.len() == 4) {
                let mut ring = c.clone(); ring.push(c[0].clone());
                feats.push(serde_json::json!({"type": "Feature", "geometry": {"type": "Polygon", "coordinates": [ring]}, "properties": props}));
            } else { unplaced.push(name_of(o).unwrap_or_default()); }
        }
        for name in unplaced { feats.push(serde_json::json!({"type": "Feature", "geometry": null, "properties": {"name": name}, "geometry_absent": "a KML GroundOverlay with neither a LatLonBox nor a LatLonQuad states no place"})); }
        for tag in ["NetworkLink", "Model", "Track"] {
            let mut found = Vec::new(); root.descendants(tag, &mut found);
            for e in found { feats.push(serde_json::json!({"type": "Feature", "geometry": null, "properties": {"name": name_of(e)}, "geometry_absent": format!("a KML {tag} is not a vector geometry and is not read")})); }
        }
    }
    Ok(serde_json::json!({"type": "FeatureCollection", "features": feats, "converted_from": kind, "elements_without_coordinates_skipped": skipped}))
}

#[cfg(test)]
mod carried_result_tests {
    use super::*;

    #[test]
    fn typed_results_reach_analysis_only_on_success() {
        let a = results_as_analysis(GeoModalityOutput { success: true, geocoded: Some(vec![GeocodedPlace::default()]), ..Default::default() }).analysis.expect("a successful result is carried");
        assert_eq!(a.geocoded_places.len(), 1);
        assert!(results_as_analysis(GeoModalityOutput { success: false, geocoded: Some(vec![GeocodedPlace::default()]), ..Default::default() }).analysis.is_none());
        assert!(results_as_analysis(GeoModalityOutput { success: true, ..Default::default() }).analysis.is_none());
    }
}
