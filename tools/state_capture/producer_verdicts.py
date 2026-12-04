"""One verdict for every graph input list that has no producer (written 2026-12-03). These are ASSESSMENTS from what each field means and which readers exist; they were NOT proven
against sample files. `gen_handoff.py` joins them to its scan and names any list that has none here.

FORMAT  a file format states it: write or extend a native reader (the note names where it is stated)
COMPUTE computable from data the crate already reads: write the algorithm; its settings must be stated by the caller, and it needs data to check it against
MODEL   recognition or judgement: needs a trained model or a judged call site (rules only nominate)
STATED  only the caller, a person, an experiment or an instrument log states it: pass it in `analysis`; a file reader only if a file that carries it is chosen
EXTERNAL needs a database or engine that is the owner's decision to add
"""

V = {}


def put(modality, verdict, note, names):
    for n in names.split():
        assert (modality, n) not in V, (modality, n)
        V[(modality, n)] = (verdict, note)


# 3D: scene data. The glTF / OBJ readers carry part of it; the rest is stated by .blend (no native .blend reader) or by an export script.
put("3D", "FORMAT", "glTF extensions / nodes (KHR_lights_punctual, cameras, skins, morph weights, extras); extend the glTF reader", "lights cameras vertex_weights armatures actions fcurves textures shader_textures custom_attributes id_properties")
put("3D", "FORMAT", "stated only by .blend: needs a native .blend reader or a stated export from Blender", "nla_blends nla_tracks collections curves surfaces volumes metaballs grease_pencil_layers constraints vertex_groups drivers modifiers geometry_node_trees rigid_bodies soft_bodies cloth_sims fluid_domains smoke_domains particle_systems hair_systems force_fields dynamic_paint_surfaces physics_caches shader_nodes speakers render_settings render_layers compositor_trees vse_strips motion_tracks tracking_markers solved_cameras libraries")
put("3D", "COMPUTE", "from vertex positions: bounds overlap / containment / distance with a caller-stated tolerance", "spatial_relationships")

put("BCI", "STATED", "experiment design / montage / subject log", "regions region_connections feedback_events electrode_labels impedances_kohm actions error_ties")
put("BCI", "FORMAT", "EDF+ / BDF annotations, BrainVision or NWB carry channel names, spike times and band signals", "neural_signals spike_trains motor_imagery_epochs lfp_bands")
put("BCI", "COMPUTE", "from epochs and labels the caller states (CSP, ERP averaging, tuning curves, phase locking, features)", "csp_components erp_components tuning phase_locking state_features")

put("CAD", "FORMAT", "STEP AP203 / AP214 / AP242 product structure, PMI and materials; extend the STEP reader", "assemblies components assembly_constraints dimensions tolerance_chains materials")
put("CAD", "FORMAT", "stated by native CAD / drawing files (FCStd sketches and TechDraw pages, DXF)", "sketches drawing_views drawing_annotations")
put("CAD", "EXTERNAL", "results of a structural solver", "deformations")

put("IMU", "COMPUTE", "threshold crossings on acceleration; the threshold must be stated", "shock_events")

put("audio", "MODEL", "speaker, genre, instrument and affect recognition", "speakers genre instruments valence_curve")
put("audio", "COMPUTE", "pitch and beat tracking over the decoded samples (shared/acoustics.rs)", "downbeats melody")

put("biology", "FORMAT", "KGML / SBML / BioPAX state these; those readers graph directly and do not fill this list", "pathway_interactions metabolites metabolic_reactions gene_regulatory_network protein_interaction_network")
put("biology", "FORMAT", "h5ad / 10x / spatial transcriptomics files (no native reader)", "cell_types cell_clusters spatial_domains")
put("biology", "STATED", "annotation of an experiment or study", "regulatory_elements cellular_processes cell_signaling_events organelles tissues tissue_compartments organs organ_systems physiological_states organism_phenotypes stated_correlations ecological_interactions habitat_features")
put("biology", "MODEL", "histology image recognition", "histology_features")
put("biology", "EXTERNAL", "disease / drug databases", "disease_associations drug_targets")

put("chemistry", "FORMAT", "reaction and pathway files (RXN / RDF, KGML)", "pathways reaction_centers")
put("chemistry", "COMPUTE", "from the molecular graph (CIP assignment, rule-based filters)", "stereochemistry drug_likeness")
put("chemistry", "EXTERNAL", "needs reference data or a quantum / kinetics engine", "mechanism thermodynamics kinetics")

put("control", "STATED", "the system design states it", "regulation_to_zero actuators feedback_loops")
put("control", "COMPUTE", "design methods over a stated plant; weights and operating points must be stated", "gain_schedules mpc_problems")

put("depth", "STATED", "capture setup: which surface, mesh source, scan position, labels", "surface_of mesh_sources scan_positions classification_labels")
put("depth", "COMPUTE", "registration, normals, depth maps, patches, occlusion and change between stated clouds", "registrations cluster_normals depth_maps surface_patches occlusion_regions change_detections")
put("depth", "MODEL", "object and scene recognition", "classified_objects scene_understanding")

put("electromagnetic", "STATED", "survey / link design: obstacles, pattern ownership, envelopes, modelled paths", "obstructions pattern_of envelopes model_paths diffractions")
put("electromagnetic", "COMPUTE", "from IQ samples (SigMF is read): spectra, occupancy, detection; thresholds stated", "spectrum_snapshots frequency_occupancy detected_signals unclassified_signals interference_events")
put("electromagnetic", "COMPUTE", "from array geometry and synchronised captures, or from stated antennas and terrain", "doa_estimates tdoa_localizations propagation_paths coverage_maps propagation_models")
put("electromagnetic", "FORMAT", "antenna pattern files (MSI / NSMA)", "antenna_patterns")
put("electromagnetic", "MODEL", "emitter and interference-source identification", "emitters interference_sources")

put("geospatial", "FORMAT", "GeoJSON / Shapefile / GPX / OSM history", "boundaries trajectories versions topology")
put("geospatial", "STATED", "which source a terrain came from", "terrain_sources")
put("geospatial", "COMPUTE", "from the elevation grid (dem.rs) and vector layers; observer, level and tolerance stated", "terrain_models elevation_profiles connectivity_graph viewsheds flood_zones change_regions")

put("haptic", "STATED", "the instrument or experiment records which surfaces, contacts and objects", "slides contact_events contact_points")
put("haptic", "COMPUTE", "from force / pressure / vibration time series; sensor calibration and thresholds stated", "deformations contact_sequence pressure_maps torque_profiles shear_force_vectors vibration_events vibration_spectra texture_descriptors compliance_model deformation_maps contact_geometry grip_analysis")
put("haptic", "MODEL", "texture / material / pose recognition", "texture_classification material_identification object_pose_estimate")

put("hyperspectral", "STATED", "acquisition series and bad-band list (ENVI header `bbl` can state the latter)", "temporal_observations bad_band_mask")
put("hyperspectral", "COMPUTE", "from the cube: endmember extraction, anomaly scores; counts and thresholds stated", "endmembers anomaly_pixels")
put("hyperspectral", "MODEL", "classification against a library or trained model", "material_map chemical_components vegetation_health plant_stress_indicators classified_classes")

put("image", "MODEL", "object, region, text and face recognition (or an OCR tool)", "objects regions text_regions faces")
put("image", "COMPUTE", "saliency, line detection, depth ordering", "focal_points leading_lines depth_layers")

put("kinematics", "FORMAT", "URDF / MJCF / SDF / OSIM state end links, transmissions and mappings", "end_effectors transmission_ratios bio_mech_mappings")
put("kinematics", "STATED", "force-plate placement", "grf_sites")
put("kinematics", "COMPUTE", "from the chain, joint ranges and recorded motion / force data", "reachable_poses singularities ground_reaction_forces joint_moments center_of_mass_trajectory")

put("math", "COMPUTE", "extend the native parser over stated proof text (steps, named uses, scope, dependencies)", "steps axioms_used theorems_used definitions_used scope_tree dependencies content_keywords proof_analysis")
put("math", "MODEL", "finding a gap in a proof is a judgement", "gaps")

put("network", "FORMAT", "device configurations and dumps; extend netconf.rs", "subnets routers switches firewalls load_balancers wireless_aps bgp_peers vlans security_zones")
put("network", "FORMAT", "cloud / cluster / service manifests (Terraform state, Kubernetes YAML)", "services service_dependencies cloud_vpcs overlay_networks kubernetes_services")
put("network", "COMPUTE", "counted from a packet capture (pcap.rs)", "top_talkers protocol_distribution")

put("proteomics", "FORMAT", "UniProt features, PDB / mmCIF, mzIdentML / MaxQuant tables, OrthoXML", "protein_isoforms ubiquitination_sites cleavage_sites complexes ms_identifications ms_quantifications peptide_evidence orthologs paralog_clusters")
put("proteomics", "EXTERNAL", "interaction databases", "protein_protein_interactions protein_dna_interactions")
put("proteomics", "COMPUTE", "statistics over stated replicates / kinetic series", "differential_expression enzyme_activities")

put("radar", "STATED", "platform log and collection facts", "lineage images_of operating_mode polarizations platform_data")
put("radar", "COMPUTE", "from I/Q data whose layout is stated; thresholds stated", "detections range_doppler_map clutter_regions polarimetric_decompositions velocity_vectors point_cloud_3d")
put("radar", "MODEL", "weather and material classification", "precipitation_cells material_signatures")

put("sonar", "STATED", "survey log, sound-speed cast, platform data", "sound_speed_profile platform_data")
put("sonar", "FORMAT", "survey formats XTF / JSF / S7K / GSF (no native reader)", "echo_returns acoustic_point_cloud sub_bottom_layers beamforming")
put("sonar", "COMPUTE", "echo detection, Doppler, shadows, ray tracing over stated samples and geometry", "echo_detections velocities shadows ray_paths scatterers current_vectors")
put("sonar", "MODEL", "target, fish-school and biological recognition", "targets clutter_echoes subsurface_features biological_detections fish_school_detections")

put("sound", "MODEL", "source, vocalisation and individual recognition", "background_events vocalizations individual_identifications")
put("sound", "COMPUTE", "from samples and stated microphone geometry: sequences, localisation, noise profile, indices", "echolocation_sequences source_localizations propagation_paths ambient_noise_profile soundscape_indices")

put("thermal", "STATED", "building / scene facts and sensor information", "bridges flux_through adjacent_cold geo_extent sensor_info")
put("thermal", "COMPUTE", "from radiometric frames whose units are stated", "temperature_histogram hotspots coldspots thermal_gradients isothermal_contours land_surface_temp temporal_frames")
put("thermal", "MODEL", "material, heat-source and living-body recognition", "material_zones heat_sources biological_signatures")

put("video", "COMPUTE", "shot boundaries and tracks over decoded frames", "shots object_tracks")
put("video", "COMPUTE", "run the audio pipeline over the video's sound track and carry its segments", "speech_segments music_segments")
