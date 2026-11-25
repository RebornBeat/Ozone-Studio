# K17 worklist — ANALYSIS-class types and the fields that may already carry their product (heuristic by words; verify at the call site)

119 of 247 types have at least one same-word field in their modality source (candidates); 128 have none.

## 3D

- `BoundTo` → `bounding_box`, `bounding_boxes`
- `ShapeKeyAffects` → `collision_shape`, `custom_shape_id`, `keyframe_count`, `keyframe_ids`, `keywords`, `reference_key`, `shape_key_count`, `shape_key_ids`
- `DrivenBy` → **no field shares a word — product absent (measurement gap)**
- `Animates` → **no field shares a word — product absent (measurement gap)**
- `Drives` → **no field shares a word — product absent (measurement gap)**
- `KeyframeAt` → `keyframe_count`, `keyframe_ids`
- `NLABlends` → `nla_tracks`
- `ModifiesAnimation` → **no field shares a word — product absent (measurement gap)**
- `CollidesWith` → **no field shares a word — product absent (measurement gap)**
- `CachedAs` → **no field shares a word — product absent (measurement gap)**
- `HasModifier` → `apply_modifiers`, `has_custom_normals`, `has_non_manifold_edges`, `has_normals`, `has_uvs`, `has_vertex_colors`, `modifier_id`, `modifier_ids`
- `TextureUses` → `texture_id`, `texture_ids`, `texture_type`, `textures`, `uses_fields`
- `ShaderConnectsTo` → `shader_nodes`
- `UVLayerOf` → `grease_pencil_layers`, `layer_id`, `layer_index`, `render_layers`, `uv_layer_count`, `vertex_color_layer_count`
- `ExportsToMJCF` → **no field shares a word — product absent (measurement gap)**
- `SoundDescribes` → `sound_path`
- `MaterialFrom126` → `material_id`, `material_ids`, `material_name`, `material_slot`, `materialized_path`, `materials`
- `SimilarTo` → **no field shares a word — product absent (measurement gap)**

## CAD

- `ParametricDrivesFeature` → `child_feature_ids`, `feature_count`, `feature_id`, `feature_type`, `features`, `is_parametric`, `lhs_feature_id`, `parametric_relations`
- `FeatureCreatesBody` → `body_count`, `body_id`, `child_feature_ids`, `feature_count`, `feature_id`, `feature_type`, `features`, `lhs_feature_id`
- `FeatureCreatesFace` → `adjacent_face_ids`, `applies_to_face_ids`, `child_feature_ids`, `face_count`, `face_id`, `face_ids`, `faces`, `faces_consumed`
- `FeatureConsumesBody` → `body_count`, `body_id`, `child_feature_ids`, `feature_count`, `feature_id`, `feature_type`, `features`, `lhs_feature_id`
- `BoundsFace` → `adjacent_face_ids`, `applies_to_face_ids`, `face_count`, `face_id`, `face_ids`, `faces`, `faces_consumed`, `faces_created`
- `ConnectsVertex` → `end_vertex_id`, `start_vertex_id`, `vertex_count`, `vertex_id`
- `ConstrainsComponent` → `component_a_id`, `component_b_id`, `component_count`, `components`
- `ToleranceChain` → `angle_tolerance_deg`, `chord_tolerance_mm`, `projected_tolerance_zone`, `tolerance_chain`, `tolerance_class`, `tolerance_id`, `tolerance_type`, `tolerance_value_mm`
- `GDTAppliesTo` → `applies_to_face_ids`, `gdt_frame_id`, `gdt_frames`
- `DatumOf` → `datum_label`, `datum_references`
- `RequiresMaterial` → `material`, `material_class`, `material_condition`, `material_id`, `material_name`, `materialized_path`, `materials`
- `ConstraintLimitsDeformation` → `assembly_constraints`, `constraint_count`, `constraint_id`, `constraint_type`, `constraints`, `sketch_constraints`
- `ToleranceAffectsAssemblyFit` → `angle_tolerance_deg`, `assembly_constraints`, `assembly_id`, `chord_tolerance_mm`, `is_assembly`, `parent_assembly_id`, `part_or_assembly_id`, `projected_tolerance_zone`
- `MatesWidth` → **no field shares a word — product absent (measurement gap)**

## IMU

- `AcceleratesAlong` → **no field shares a word — product absent (measurement gap)**
- `RotatesAbout` → **no field shares a word — product absent (measurement gap)**
- `ExperiencesForce` → `impact_force_estimate_n`
- `SensorMeasures` → `sensor_model`

## biology

- `CatalyzedBy` → **no field shares a word — product absent (measurement gap)**
- `UpstreamOf` → **no field shares a word — product absent (measurement gap)**
- `DownstreamOf` → `downstream_effect`
- `SubstrateOf` → **no field shares a word — product absent (measurement gap)**
- `ProductOf` → **no field shares a word — product absent (measurement gap)**
- `BoundTo` → **no field shares a word — product absent (measurement gap)**
- `Transcribes` → **no field shares a word — product absent (measurement gap)**
- `ExpressedIn` → **no field shares a word — product absent (measurement gap)**
- `DrivesProcess` → `associated_processes`, `cellular_processes`, `process_id`, `process_type`, `processing_notes`
- `InhibitsProcess` → `associated_processes`, `cellular_processes`, `process_id`, `process_type`, `processing_notes`
- `OccursIn` → **no field shares a word — product absent (measurement gap)**
- `Differentiates` → **no field shares a word — product absent (measurement gap)**
- `CommunicatesWith` → **no field shares a word — product absent (measurement gap)**
- `LigandReceptorOf` → `ligand`, `receptor`
- `LocatedIn` → **no field shares a word — product absent (measurement gap)**
- `AssociatedWith` → `associated_diseases`, `associated_genes`, `associated_pathologies`, `associated_pathways`, `associated_processes`
- `PathologyOf` → **no field shares a word — product absent (measurement gap)**
- `RegulatesOrgan` → `organ_id`, `organ_ids`, `organ_involvement`, `organ_system`, `organ_systems`, `organelle_id`, `organelles`, `organism`
- `CorrelatesWith` → **no field shares a word — product absent (measurement gap)**
- `CausesDisease` → `associated_diseases`, `disease_associations`, `disease_name`, `disease_type`, `is_disease_related`
- `PhenotypeOf` → `organism_phenotypes`, `phenotype_class`, `phenotype_id`
- `DrugTargetedBy` → `drug_name`, `drug_targets`, `drugbank_id`
- `PolllinatesOrDispurses` → **no field shares a word — product absent (measurement gap)**
- `InhabitedBy` → **no field shares a word — product absent (measurement gap)**

## chemistry

- `ReactsWith` → **no field shares a word — product absent (measurement gap)**
- `Produces` → **no field shares a word — product absent (measurement gap)**
- `CatalyzedBy` → **no field shares a word — product absent (measurement gap)**
- `SimilarTo` → `similarity`
- `IsomerOf` → **no field shares a word — product absent (measurement gap)**
- `DescribedBy` → **no field shares a word — product absent (measurement gap)**
- `ImplementedBy` → **no field shares a word — product absent (measurement gap)**

## code

- `Exports` → `exports`, `planned_exports`
- `DependsOn` → **no field shares a word — product absent (measurement gap)**
- `References` → **no field shares a word — product absent (measurement gap)**
- `TypeOf` → `conflict_type`, `dependency_type`, `edge_type`, `export_type`, `hook_type`, `new_types`, `node_type`, `param_type`
- `RelatesTo` → **no field shares a word — product absent (measurement gap)**
- `SimilarTo` → **no field shares a word — product absent (measurement gap)**
- `AlternativeTo` → **no field shares a word — product absent (measurement gap)**
- `Refactors` → **no field shares a word — product absent (measurement gap)**
- `Tests` → **no field shares a word — product absent (measurement gap)**

## control

- `Stabilizes` → **no field shares a word — product absent (measurement gap)**
- `OutputsTrajectory` → `control_trajectory`, `n_outputs`, `output_trajectory`, `outputs`, `state_trajectory`
- `FeedforwardTo` → **no field shares a word — product absent (measurement gap)**
- `MeasuredBy` → `measured_quantity`, `measured_value`
- `NoisyFrom` → **no field shares a word — product absent (measurement gap)**
- `CascadeOuter` → `outer_loop_id`
- `OutputToZero` → `n_outputs`, `output_equilibrium`, `output_index`, `output_lower`, `output_names`, `output_range`, `output_trajectory`, `output_upper`
- `SetPointFor` → `entry_point`, `operating_point`, `schedule_breakpoints`, `settling_time_max_sec`, `settling_time_sec`, `target_settling_time_sec`, `terminal_set`
- `GainScheduledBy` → `dc_gain`, `feedback_gain`, `gain`, `gain_crossover_freq_rad_s`, `gain_margin_db`, `gain_margin_min_db`, `lqr_gain`, `schedule_gains`

## depth

- `DistanceTo` → **no field shares a word — product absent (measurement gap)**
- `SurfaceGeometryOf` → `surface_area_m2`, `surface_patches`
- `FillsVolume` → `estimated_room_volume_m3`, `free_space_volume_m3`, `occluded_volume_m3`, `volume_m3`
- `AbovePlane` → `ceiling_plane_id`, `extracted_planes`, `floor_plane_id`, `plane_id`, `plane_type`, `planes`, `wall_plane_ids`
- `BelowPlane` → `ceiling_plane_id`, `extracted_planes`, `floor_plane_id`, `plane_id`, `plane_type`, `planes`, `wall_plane_ids`
- `ReconstructedFrom` → `reconstructed_meshes`
- `ScanCoverage` → `scan_count`, `scan_positions`, `scan_range_m`
- `NormalField` → `has_normals`, `normal`

## dna

- `TranscribesTo` → **no field shares a word — product absent (measurement gap)**
- `TranslatesTo` → **no field shares a word — product absent (measurement gap)**
- `RegulatedBy` → **no field shares a word — product absent (measurement gap)**
- `Regulates` → **no field shares a word — product absent (measurement gap)**
- `UpstreamOf` → **no field shares a word — product absent (measurement gap)**
- `DownstreamOf` → **no field shares a word — product absent (measurement gap)**
- `SplicedTo` → **no field shares a word — product absent (measurement gap)**
- `HomologousTo` → **no field shares a word — product absent (measurement gap)**
- `SimilarTo` → `similarity`
- `DescribedBy` → **no field shares a word — product absent (measurement gap)**
- `ImplementedBy` → **no field shares a word — product absent (measurement gap)**

## electromagnetic

- `ObstructedBy` → **no field shares a word — product absent (measurement gap)**
- `ReflectsFrom` → **no field shares a word — product absent (measurement gap)**
- `DiffractsAround` → **no field shares a word — product absent (measurement gap)**
- `TDOALocalizes` → `tdoa_localizations`, `tdoa_measurements_sec`
- `AntennaPatternOf` → `antenna_gain_dbi`, `antenna_height_m`, `antenna_pattern`, `antenna_patterns`, `antenna_type`, `gain_pattern_e_plane`, `gain_pattern_h_plane`, `pattern_id`
- `TemporallyCorrelatedWith` → **no field shares a word — product absent (measurement gap)**
- `SameEmitterAs` → `emitter_class`, `emitter_id`, `emitters`
- `PropagationModelOf` → `model`, `model_id`, `model_type`, `propagation_mode`, `propagation_model`, `propagation_models`, `propagation_paths`

## geospatial

- `LocatedAt` → **no field shares a word — product absent (measurement gap)**
- `ConnectsTo` → **no field shares a word — product absent (measurement gap)**
- `ServedBy` → **no field shares a word — product absent (measurement gap)**
- `ChangedTo` → `area_changed_km2`
- `GeocodedFrom` → `geocoded`, `geocoded_places`
- `DerivedFromTerrain` → `terrain_model_id`, `terrain_models`, `terrain_result`
- `OnRoute` → `route`, `route_id`, `route_type`, `routes`
- `HasElevationProfile` → `elevation_gain_m`, `elevation_loss_m`, `elevation_m`, `elevation_profiles`, `has_cycles`, `max_elevation_m`, `mean_elevation_m`, `min_elevation_m`
- `NearTo` → **no field shares a word — product absent (measurement gap)**

## haptic

- `FeelsForce` → `contact_force_n`, `force_closure`, `force_concentration`, `force_n`, `force_profiles`, `force_x_n`, `force_y_n`, `force_z_n`
- `CausesVibration` → `vibration_events`, `vibration_spectra`, `vibration_spectrum`
- `CharacterizesMaterial` → `material_identification`, `material_name`, `material_stiffness_n_per_mm`, `materialized_path`
- `CorrelatesWithNormal` → `is_normalized`, `mean_normal_force_n`, `normal_direction`, `normal_force_at_slip_n`, `normal_force_n`
- `SlidesOn` → **no field shares a word — product absent (measurement gap)**
- `IdentifiesMaterial` → `material_identification`, `material_name`, `material_stiffness_n_per_mm`, `materialized_path`
- `DeformsUnder` → **no field shares a word — product absent (measurement gap)**
- `ContactLocatedAt` → `contact_area_mm2`, `contact_ellipse_angle_deg`, `contact_ellipse_major_mm`, `contact_ellipse_minor_mm`, `contact_events`, `contact_force_n`, `contact_geometry`, `contact_location_world`

## hyperspectral

- `SimilarSpectralCurve` → `spectral_id`, `spectral_index`, `spectral_index_value`, `spectral_mean`, `spectral_range_nm`, `spectral_resolution_nm`, `spectral_signatures`
- `TemporalChangeFrom` → `change_type`
- `ClassifiedAs` → `classified_classes`
- `VegetationIndexOf` → `file_path_or_index`, `index_grid`, `index_id`, `index_type`, `source_chunk_index`, `spectral_index`, `spectral_index_value`, `step_index`
- `StressIndicatorOf` → `indicator_id`, `plant_stress_indicators`, `stress_causes`, `stress_type`, `stressed_fraction`

## image

- `SimilarTo` → `color_similarity`, `composition_similarity`, `overall_similarity`, `structural_similarity`, `visual_similarity`
- `DescribedBy` → **no field shares a word — product absent (measurement gap)**
- `Describes` → **no field shares a word — product absent (measurement gap)**
- `ImplementedBy` → **no field shares a word — product absent (measurement gap)**
- `Represents` → **no field shares a word — product absent (measurement gap)**

## kinematics

- `KinematicallyLinked` → **no field shares a word — product absent (measurement gap)**
- `LinkConnects` → `child_link`, `child_link_id`, `link_a`, `link_a_id`, `link_b`, `link_b_id`, `link_id`, `link_ids`
- `ParentJoint` → `base_joint_id`, `child_joint_ids`, `distal_joint_id`, `input_joint_id`, `joint_angle_means`, `joint_angles_current`, `joint_angles_home`, `joint_angles_rad`
- `ChildJoint` → `base_joint_id`, `child_joint_ids`, `child_link`, `child_link_id`, `distal_joint_id`, `input_joint_id`, `joint_angle_means`, `joint_angles_current`
- `DrivesJoint` → `base_joint_id`, `child_joint_ids`, `distal_joint_id`, `input_joint_id`, `joint_angle_means`, `joint_angles_current`, `joint_angles_home`, `joint_angles_rad`
- `GearMatesTo` → `gear_ratio`
- `TransmittedThrough` → **no field shares a word — product absent (measurement gap)**
- `BioKinematicToMecha` → `kinematic_chains`, `kinematic_pair`, `mechanism_joints`, `mechanism_links`
- `SegmentProximal` → `adjacent_segment_ids`, `body_segment`, `body_segments`, `insertion_segment_id`, `origin_segment_id`, `proximal_joint_id`, `segment_id`, `segment_type`
- `SegmentDistal` → `adjacent_segment_ids`, `body_segment`, `body_segments`, `distal_joint_id`, `insertion_segment_id`, `origin_segment_id`, `segment_id`, `segment_type`
- `StepEventOccursIn` → `cadence_steps_per_min`, `created_by_step`, `event_id`, `event_type`, `step_event_ids`, `step_events`, `step_index`, `step_length_m`
- `GRFAppliesAt` → `grf_id`, `grf_magnitude_n`

## math

- `Derives` → **no field shares a word — product absent (measurement gap)**
- `Requires` → **no field shares a word — product absent (measurement gap)**
- `Implies` → **no field shares a word — product absent (measurement gap)**
- `References` → **no field shares a word — product absent (measurement gap)**
- `BindsVariable` → `introduced_variables`, `variable_name`, `variables`, `variables_by_scope`, `variables_count`
- `UsesVariable` → `introduced_variables`, `uses`, `variable_name`, `variables`, `variables_by_scope`, `variables_count`
- `Generalizes` → **no field shares a word — product absent (measurement gap)**
- `Specializes` → **no field shares a word — product absent (measurement gap)**
- `Contradicts` → **no field shares a word — product absent (measurement gap)**
- `SimilarTo` → **no field shares a word — product absent (measurement gap)**
- `ImplementedBy` → **no field shares a word — product absent (measurement gap)**
- `RepresentedBy` → **no field shares a word — product absent (measurement gap)**

## network

- `TopologicallyConnected` → `connected_subnets`
- `RoutedThrough` → **no field shares a word — product absent (measurement gap)**
- `ConnectedViaSwitch` → `connected_subnets`, `switch_id`, `switches`
- `ConnectedViaRouter` → `connected_subnets`, `origin_router_id`, `router_id`, `routers`
- `LoadBalancedBy` → `load_balancers`
- `InVLAN` → `vlan_count`, `vlan_id`, `vlans`
- `AdvertisesPrefix` → `prefix`, `prefixes_received`, `prefixes_sent`
- `ResolvedBy` → **no field shares a word — product absent (measurement gap)**
- `ForwardedBy` → **no field shares a word — product absent (measurement gap)**
- `TunneledThrough` → **no field shares a word — product absent (measurement gap)**
- `EncapsulatedIn` → **no field shares a word — product absent (measurement gap)**
- `MirroredBy` → **no field shares a word — product absent (measurement gap)**
- `BlockedBy` → **no field shares a word — product absent (measurement gap)**
- `NAT_ted_To` → `nat_rules`, `top_destinations`

## proteomics

- `HasMotif` → `binding_sequence_motif`, `motif_id`, `motif_type`, `structural_motifs`
- `HasSecondaryStructure` → `predicted_structure`, `secondary_structure_regions`, `secondary_structure_summary`, `structure_id`, `structure_ids`, `structure_method`, `structures`
- `CleavedAt` → **no field shares a word — product absent (measurement gap)**
- `DisulfideBridged` → `disulfide_bonds`
- `HasSignalPeptide` → `peptide_evidence`, `peptide_id`, `position_in_peptide`, `signal_peptides`, `signal_type`, `total_peptide_count`, `unique_peptides`
- `Catalyzes` → **no field shares a word — product absent (measurement gap)**
- `Inhibits` → **no field shares a word — product absent (measurement gap)**
- `ColocalizesWithProtein` → `parent_protein_id`, `partner_protein_id`, `protein_a_accession`, `protein_a_id`, `protein_b_accession`, `protein_b_id`, `protein_dna_interactions`, `protein_id`
- `BindsLigand` → `ligand_chembl`, `ligand_chembl_id`, `ligand_name`, `ligand_pubchem_cid`, `ligand_smiles`, `protein_ligand_interactions`
- `InhibitedBy` → **no field shares a word — product absent (measurement gap)**
- `ActivatedBy` → **no field shares a word — product absent (measurement gap)**
- `SubstrateOf` → `substrate_specificity`, `substrates`
- `CoexpressedWith` → **no field shares a word — product absent (measurement gap)**
- `OrthologTo` → `ortholog_id`, `orthologs`, `orthology_type`
- `ParalogTo` → `paralog_clusters`
- `DerivedFromGene` → `gene_family`, `gene_name`

## radar

- `DetectedAtRange` → `detected_features`, `max_unambiguous_range_m`, `peak_range_m`, `range_bins`, `range_doppler_map`, `range_m`, `range_max_m`, `range_min_m`
- `InterferesWith` → **no field shares a word — product absent (measurement gap)**
- `FormsImageOf` → `image_file_path`, `image_id`, `sar_image`, `sar_images`, `source_sar_image_id`
- `DerivedFromPulse` → `pulse_compressed_profiles`, `pulse_duration_us`, `pulse_index`, `pulse_result`
- `LocatedAt` → **no field shares a word — product absent (measurement gap)**
- `AssociatedWeather` → `associated_target_id`, `weather_patterns`, `weather_result`
- `Performs` → **no field shares a word — product absent (measurement gap)**
- `Implies` → **no field shares a word — product absent (measurement gap)**
- `Contradicts` → **no field shares a word — product absent (measurement gap)**
- `Elaborates` → **no field shares a word — product absent (measurement gap)**
- `Summarizes` → **no field shares a word — product absent (measurement gap)**
- `Supports` → **no field shares a word — product absent (measurement gap)**
- `CausedBy` → **no field shares a word — product absent (measurement gap)**
- `Enables` → **no field shares a word — product absent (measurement gap)**
- `Prevents` → **no field shares a word — product absent (measurement gap)**
- `FunctionalRole` → **no field shares a word — product absent (measurement gap)**
- `InstanceOf` → **no field shares a word — product absent (measurement gap)**
- `DerivedFrom` → **no field shares a word — product absent (measurement gap)**
- `VersionOf` → `version`, `version_notes`
- `RefinesTo` → **no field shares a word — product absent (measurement gap)**
- `ForkedFrom` → **no field shares a word — product absent (measurement gap)**

## sonar

- `DetectedAtRange` → `center_range_km`, `center_range_m`, `detected_objects`, `end_range_m`, `peak_range_m`, `range_m`, `range_resolution_m`, `range_samples`
- `ReconstructsTo` → **no field shares a word — product absent (measurement gap)**
- `PenetratesTo` → **no field shares a word — product absent (measurement gap)**
- `SpeciesSignature` → `acoustic_signature_id`, `acoustic_signatures`, `identified_species`, `signature_id`, `signature_result`, `species`, `species_estimate`
- `MovingWithVelocity` → `radial_velocity_ms`
- `BeamformedFrom` → `beamformed_data`
- `FormsImageOf` → `image_file_path`, `image_id`, `sas_image`
- `ShadowedBy` → **no field shares a word — product absent (measurement gap)**
- `PropagatesThrough` → **no field shares a word — product absent (measurement gap)**
- `ScatteredBy` → **no field shares a word — product absent (measurement gap)**
- `RefractedBy` → **no field shares a word — product absent (measurement gap)**
- `GeoreferencedAt` → **no field shares a word — product absent (measurement gap)**

## sound

- `ReconstructsTo` → **no field shares a word — product absent (measurement gap)**
- `DerivedFromRawWaveform` → `waveform`
- `ExpressesState` → `state`, `state_history`
- `SameIndividualAs` → `individual_id`, `individual_identifications`
- `PropagatesVia` → **no field shares a word — product absent (measurement gap)**
- `MaskingOf` → **no field shares a word — product absent (measurement gap)**
- `AmplitudeModulatedBy` → `amplitude_db`, `peak_amplitude_db`, `rms_amplitude_db`
- `HarmonicOf` → `harmonics`

## thermal

- `AffectsBiologicalProcess` → `biological_signatures`, `processing_notes`
- `CausesExpansion` → **no field shares a word — product absent (measurement gap)**
- `CausesContraction` → **no field shares a word — product absent (measurement gap)**
- `ThermalBridgeTo` → `isothermal_contours`, `thermal_class`, `thermal_diffusivity`, `thermal_gradients`, `thermal_signature_id`
- `HeatFluxThrough` → `flux_grid_w_per_m2`, `heat_flux_map`, `heat_loss_estimate_w`, `heat_sources`, `max_flux_w_per_m2`, `mean_flux_w_per_m2`, `urban_heat_island_delta_k`
- `EvolutionOf` → **no field shares a word — product absent (measurement gap)**

## video

- `AppearsIn` → **no field shares a word — product absent (measurement gap)**
- `SynchronizedWith` → **no field shares a word — product absent (measurement gap)**
- `SimilarTo` → **no field shares a word — product absent (measurement gap)**
- `TransitionsTo` → **no field shares a word — product absent (measurement gap)**
- `ContinuesFrom` → **no field shares a word — product absent (measurement gap)**
- `DescribedBy` → **no field shares a word — product absent (measurement gap)**
- `TranscribedAs` → **no field shares a word — product absent (measurement gap)**

