# Producers: graph inputs that nothing fills

A builder can only emit an edge if some code (or the caller of `CreateGraph`) fills the list it reads. For each list field of each modality's analysis structure, this table says
whether a TEXT SEARCH finds code inside that crate that fills it. "NONE FOUND" means: a reader, detector or tool is the next piece of work (or the field is meant to come from a
caller / model). The search can miss producers built in unusual ways, and "found" does not mean it works.

**Important:** a reader that builds a graph DIRECTLY (KGML, SBML, BioPAX, GMT, network dumps, interaction lists, OrthoXML, GFF3 …) does not fill these lists at all; its edges appear through that
reader even where this table says NONE FOUND for the same modality.

Hand-checked notes on the newest relationship fields are in `docs/TO_EMIT_NEXT_ALL_2026-12-02.md` §E, §F, F.1, F.2.

## 3D — 44 of 54 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| ThreeDStatedLinks | vertex_weights | `Vec<VertexWeights>` | **NONE FOUND** |
| ThreeDStatedLinks | shader_textures | `Vec<ShaderTexture>` | **NONE FOUND** |
| ThreeDStatedLinks | nla_blends | `Vec<NlaBlend>` | **NONE FOUND** |
| ThreeDAnalysisResult | scenes | `Vec<SceneInfo>` | glue.rs:182 |
| ThreeDAnalysisResult | collections | `Vec<CollectionInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | objects | `Vec<ObjectInfo>` | glue.rs:218 |
| ThreeDAnalysisResult | meshes | `Vec<MeshInfo>` | glue.rs:160 |
| ThreeDAnalysisResult | curves | `Vec<CurveInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | surfaces | `Vec<SurfaceInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | volumes | `Vec<VolumeInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | metaballs | `Vec<MetaballInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | grease_pencil_layers | `Vec<GreasePencilLayerInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | armatures | `Vec<ArmatureInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | bones | `Vec<BoneInfo>` | main.rs:2842 |
| ThreeDAnalysisResult | constraints | `Vec<ConstraintInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | shape_keys | `Vec<ShapeKeyInfo>` | glue.rs:211 |
| ThreeDAnalysisResult | vertex_groups | `Vec<VertexGroupInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | actions | `Vec<ActionInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | gltf_animations | `Vec<serde_json::Value>` | glue.rs:193 |
| ThreeDAnalysisResult | gltf_skins | `Vec<serde_json::Value>` | glue.rs:197 |
| ThreeDAnalysisResult | fcurves | `Vec<FCurveInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | drivers | `Vec<DriverInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | nla_tracks | `Vec<NLATrackInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | modifiers | `Vec<ModifierInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | geometry_node_trees | `Vec<GeometryNodeTree>` | **NONE FOUND** |
| ThreeDAnalysisResult | rigid_bodies | `Vec<RigidBodyInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | soft_bodies | `Vec<SoftBodyInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | cloth_sims | `Vec<ClothSimInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | fluid_domains | `Vec<FluidDomainInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | smoke_domains | `Vec<SmokeDomainInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | particle_systems | `Vec<ParticleSystemInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | hair_systems | `Vec<HairSystemInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | force_fields | `Vec<ForceFieldInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | dynamic_paint_surfaces | `Vec<DynamicPaintInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | physics_caches | `Vec<PhysicsCacheInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | materials | `Vec<MaterialInfo>` | glue.rs:185 |
| ThreeDAnalysisResult | shader_nodes | `Vec<ShaderNodeInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | textures | `Vec<TextureInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | uv_maps | `Vec<UVMapInfo>` | glue.rs:207 |
| ThreeDAnalysisResult | lights | `Vec<LightInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | cameras | `Vec<CameraInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | world | `Option<WorldInfo>` | readers.rs:1072 |
| ThreeDAnalysisResult | speakers | `Vec<SpeakerInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | render_settings | `Option<RenderSettingsInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | render_layers | `Vec<RenderLayerInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | compositor_trees | `Vec<CompositorNodeTree>` | **NONE FOUND** |
| ThreeDAnalysisResult | vse_strips | `Vec<VSEStripInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | motion_tracks | `Vec<MotionTrackInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | tracking_markers | `Vec<TrackingMarkerInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | solved_cameras | `Vec<SolvedCameraInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | spatial_relationships | `Vec<SpatialRelationship3D>` | **NONE FOUND** |
| ThreeDAnalysisResult | id_properties | `Vec<IDPropertyInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | custom_attributes | `Vec<CustomAttributeInfo>` | **NONE FOUND** |
| ThreeDAnalysisResult | libraries | `Vec<LibraryInfo>` | **NONE FOUND** |

## BCI — 22 of 24 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| BCIStatedLinks | regions | `Vec<BCIRegion>` | **NONE FOUND** |
| BCIStatedLinks | region_connections | `Vec<BCIRegionConnection>` | **NONE FOUND** |
| BCIStatedLinks | tuning | `Vec<BCITuning>` | **NONE FOUND** |
| BCIStatedLinks | phase_locking | `Vec<BCIPhaseLock>` | **NONE FOUND** |
| BCIStatedLinks | error_ties | `Vec<BCIErrorTie>` | **NONE FOUND** |
| BCIStatedLinks | state_features | `Vec<BCIStateFeatures>` | **NONE FOUND** |
| BCIStatedLinks | actions | `Vec<BCIAction>` | **NONE FOUND** |
| BCIAnalysisResult | paradigm | `Option<BCIParadigm>` | main.rs:95 |
| BCIAnalysisResult | neural_signals | `Vec<NeuralSignal>` | **NONE FOUND** |
| BCIAnalysisResult | spike_units | `Vec<SpikeUnit>` | main.rs:2157 |
| BCIAnalysisResult | spike_trains | `Vec<SpikeTrain>` | **NONE FOUND** |
| BCIAnalysisResult | lfp_bands | `Vec<LFPBand>` | **NONE FOUND** |
| BCIAnalysisResult | motor_imagery_epochs | `Vec<MotorImageryEpoch>` | **NONE FOUND** |
| BCIAnalysisResult | decoded_motor_outputs | `Vec<DecodedMotorOutput>` | **NONE FOUND** |
| BCIAnalysisResult | csp_components | `Vec<CSPComponent>` | **NONE FOUND** |
| BCIAnalysisResult | p300_responses | `Vec<P300Response>` | **NONE FOUND** |
| BCIAnalysisResult | ssvep_responses | `Vec<SSVEPResponse>` | **NONE FOUND** |
| BCIAnalysisResult | erp_components | `Vec<ERPComponent>` | **NONE FOUND** |
| BCIAnalysisResult | cognitive_states | `Vec<CognitiveStateEstimate>` | **NONE FOUND** |
| BCIAnalysisResult | bci_commands | `Vec<BCICommand>` | **NONE FOUND** |
| BCIAnalysisResult | decoder_calibration | `Option<DecoderCalibration>` | **NONE FOUND** |
| BCIAnalysisResult | feedback_events | `Vec<FeedbackEvent>` | **NONE FOUND** |
| BCIAnalysisResult | electrode_labels | `Vec<String>` | **NONE FOUND** |
| BCIAnalysisResult | impedances_kohm | `Vec<f32>` | **NONE FOUND** |

## CAD — 11 of 22 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| CADAnalysisResult | parts | `Vec<PartInfo>` | main.rs:1988 |
| CADAnalysisResult | assemblies | `Vec<AssemblyInfo>` | **NONE FOUND** |
| CADAnalysisResult | components | `Vec<ComponentInstance>` | **NONE FOUND** |
| CADAnalysisResult | features | `Vec<FeatureInfo>` | main.rs:2677 |
| CADAnalysisResult | sketches | `Vec<SketchInfo>` | **NONE FOUND** |
| CADAnalysisResult | bodies | `Vec<SolidBodyInfo>` | main.rs:2627 |
| CADAnalysisResult | faces | `Vec<FaceInfo>` | brep.rs:98 |
| CADAnalysisResult | edges | `Vec<CADEdgeInfo>` | iges.rs:36 |
| CADAnalysisResult | vertices | `Vec<VertexInfo>` | iges.rs:31 |
| CADAnalysisResult | assembly_constraints | `Vec<AssemblyConstraint>` | **NONE FOUND** |
| CADAnalysisResult | sketch_constraints | `Vec<SketchConstraint>` | fcstd.rs:52 |
| CADAnalysisResult | parametric_relations | `Vec<ParametricRelation>` | main.rs:2691 |
| CADAnalysisResult | dimensions | `Vec<DimensionInfo>` | **NONE FOUND** |
| CADAnalysisResult | tolerances | `Vec<ToleranceInfo>` | main.rs:2647 |
| CADAnalysisResult | tolerance_chains | `Vec<StatedToleranceChain>` | **NONE FOUND** |
| CADAnalysisResult | gdt_frames | `Vec<GDTFrame>` | main.rs:2648 |
| CADAnalysisResult | drawing_views | `Vec<DrawingView>` | **NONE FOUND** |
| CADAnalysisResult | drawing_annotations | `Vec<DrawingAnnotation>` | **NONE FOUND** |
| CADAnalysisResult | materials | `Vec<CADMaterial>` | **NONE FOUND** |
| CADAnalysisResult | mass_properties | `Vec<MassProperties>` | main.rs:2188 |
| CADAnalysisResult | bom_entries | `Vec<BOMEntry>` | **NONE FOUND** |
| CADAnalysisResult | deformations | `Vec<StatedDeformation>` | **NONE FOUND** |

## IMU — 2 of 8 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| IMUAnalysisResult | calibration | `Option<IMUCalibration>` | main.rs:2615 |
| IMUAnalysisResult | ahrs_output | `Option<AHRSOutput>` | main.rs:2231 |
| IMUAnalysisResult | trajectory | `Option<TrajectoryEstimate>` | main.rs:2238 |
| IMUAnalysisResult | motion_classification | `Option<MotionClassificationResult>` | main.rs:2243 |
| IMUAnalysisResult | imu_events | `Vec<IMUEvent>` | main.rs:2559 |
| IMUAnalysisResult | shock_events | `Vec<ShockEvent>` | **NONE FOUND** |
| IMUAnalysisResult | vibration_spectra | `Vec<IMUVibrationSpectrum>` | **NONE FOUND** |
| IMUAnalysisResult | joint_angle_estimates | `Vec<JointAngleEstimate>` | main.rs:2684 |

## audio — 6 of 15 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| AudioAnalysisResult | segments | `Vec<AudioSegment>` | main.rs:2331 |
| AudioAnalysisResult | speakers | `Vec<Speaker>` | **NONE FOUND** |
| AudioAnalysisResult | transcription | `Option<Transcription>` | main.rs:1078 |
| AudioAnalysisResult | music_analysis | `Option<MusicAnalysis>` | main.rs:2462 |
| AudioAnalysisResult | audio_events | `Vec<AudioEvent>` | main.rs:2463 |
| AudioAnalysisResult | spectrogram | `Option<SpectrogramGrid>` | main.rs:2496 |
| MusicAnalysis | beats | `Vec<f32>` | main.rs:2019 |
| MusicAnalysis | downbeats | `Vec<f32>` | **NONE FOUND** |
| MusicAnalysis | sections | `Vec<MusicSection>` | main.rs:2078 |
| MusicAnalysis | chords | `Vec<ChordEvent>` | main.rs:2074 |
| MusicAnalysis | melody | `Option<MelodyAnalysis>` | **NONE FOUND** |
| MusicAnalysis | genre | `Option<GenreClassification>` | **NONE FOUND** |
| MusicAnalysis | instruments | `Vec<InstrumentDetection>` | **NONE FOUND** |
| MusicAnalysis | energy_curve | `Vec<(f32, f32)>` | main.rs:2113 |
| MusicAnalysis | valence_curve | `Vec<(f32, f32)>` | **NONE FOUND** |

## biology — 25 of 28 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| BiologyAnalysisResult | pathways | `Vec<BiologicalPathway>` | **NONE FOUND** |
| BiologyAnalysisResult | pathway_interactions | `Vec<PathwayInteraction>` | **NONE FOUND** |
| BiologyAnalysisResult | metabolites | `Vec<Metabolite>` | **NONE FOUND** |
| BiologyAnalysisResult | metabolic_reactions | `Vec<MetabolicReaction>` | **NONE FOUND** |
| BiologyAnalysisResult | regulatory_elements | `Vec<RegulatoryElement>` | **NONE FOUND** |
| BiologyAnalysisResult | transcription_factors | `Vec<TranscriptionFactor>` | main.rs:2834 |
| BiologyAnalysisResult | cell_types | `Vec<CellType>` | **NONE FOUND** |
| BiologyAnalysisResult | cell_clusters | `Vec<CellCluster>` | **NONE FOUND** |
| BiologyAnalysisResult | cellular_processes | `Vec<CellularProcess>` | **NONE FOUND** |
| BiologyAnalysisResult | cell_signaling_events | `Vec<SignalingEvent>` | **NONE FOUND** |
| BiologyAnalysisResult | organelles | `Vec<Organelle>` | **NONE FOUND** |
| BiologyAnalysisResult | tissues | `Vec<TissueInfo>` | **NONE FOUND** |
| BiologyAnalysisResult | tissue_compartments | `Vec<TissueCompartment>` | **NONE FOUND** |
| BiologyAnalysisResult | spatial_domains | `Vec<SpatialDomain>` | **NONE FOUND** |
| BiologyAnalysisResult | histology_features | `Vec<HistologyFeature>` | **NONE FOUND** |
| BiologyAnalysisResult | organs | `Vec<OrganInfo>` | **NONE FOUND** |
| BiologyAnalysisResult | organ_systems | `Vec<OrganSystem>` | **NONE FOUND** |
| BiologyAnalysisResult | physiological_states | `Vec<PhysiologicalState>` | **NONE FOUND** |
| BiologyAnalysisResult | organism_phenotypes | `Vec<Phenotype>` | **NONE FOUND** |
| BiologyAnalysisResult | stated_correlations | `Vec<StatedCorrelation>` | **NONE FOUND** |
| BiologyAnalysisResult | disease_associations | `Vec<DiseaseAssociation>` | **NONE FOUND** |
| BiologyAnalysisResult | drug_targets | `Vec<DrugTarget>` | **NONE FOUND** |
| BiologyAnalysisResult | species_detected | `Vec<SpeciesRecord>` | main.rs:2749 |
| BiologyAnalysisResult | ecological_interactions | `Vec<EcologicalInteraction>` | **NONE FOUND** |
| BiologyAnalysisResult | habitat_features | `Vec<HabitatFeature>` | **NONE FOUND** |
| BiologyAnalysisResult | biodiversity_metrics | `Option<BiodiversityMetrics>` | main.rs:2750 |
| BiologyAnalysisResult | gene_regulatory_network | `Vec<RegulatoryEdge>` | **NONE FOUND** |
| BiologyAnalysisResult | protein_interaction_network | `Vec<ProteinInteraction>` | **NONE FOUND** |

## chemistry — 9 of 15 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| ChemistryAnalysisResult | molecules | `Vec<MoleculeAnalysis>` | **NONE FOUND** |
| ChemistryAnalysisResult | reactions | `Vec<ReactionAnalysis>` | **NONE FOUND** |
| ChemistryAnalysisResult | pathways | `Vec<ChemicalPathway>` | **NONE FOUND** |
| MoleculeAnalysis | atoms | `Vec<Atom>` | main.rs:1348 |
| MoleculeAnalysis | bonds | `Vec<Bond>` | main.rs:1369 |
| MoleculeAnalysis | rings | `Vec<Ring>` | main.rs:1494 |
| MoleculeAnalysis | functional_groups | `Vec<FunctionalGroup>` | main.rs:1424 |
| MoleculeAnalysis | stereochemistry | `Option<Stereochemistry>` | **NONE FOUND** |
| MoleculeAnalysis | structure_3d | `Option<Structure3D>` | main.rs:1449 |
| MoleculeAnalysis | drug_likeness | `Option<DrugLikeness>` | **NONE FOUND** |
| MoleculeAnalysis | geometry | `Option<MoleculeGeometry>` | main.rs:1467 |
| ReactionAnalysis | mechanism | `Option<ReactionMechanism>` | **NONE FOUND** |
| ReactionAnalysis | thermodynamics | `Option<ReactionThermodynamics>` | **NONE FOUND** |
| ReactionAnalysis | kinetics | `Option<ReactionKinetics>` | **NONE FOUND** |
| ReactionAnalysis | reaction_centers | `Vec<usize>` | **NONE FOUND** |

## code — 0 of 10 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| CodeAnalysisResult | functions | `Vec<FunctionDef>` | main.rs:978 |
| CodeAnalysisResult | classes | `Vec<ClassDef>` | main.rs:2672 |
| CodeAnalysisResult | imports | `Vec<ImportDef>` | main.rs:909 |
| CodeAnalysisResult | exports | `Vec<ExportDef>` | main.rs:2746 |
| CodeAnalysisResult | variables | `Vec<VariableDef>` | main.rs:2747 |
| CodeAnalysisResult | type_definitions | `Vec<TypeDef>` | main.rs:2748 |
| CodeAnalysisResult | comments | `Vec<Comment>` | main.rs:2749 |
| CodeAnalysisResult | function_calls | `Vec<FunctionCall>` | main.rs:2757 |
| CodeAnalysisResult | entry_points | `Vec<String>` | main.rs:2768 |
| CodeAnalysisResult | call_sequence | `Vec<CallSequenceEntry>` | main.rs:2768 |

## control — 11 of 16 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| StabilityAnalysis | poles | `Vec<Pole>` | main.rs:1753 |
| ControlStatedLinks | regulation_to_zero | `Vec<RegulationTarget>` | **NONE FOUND** |
| ControlStatedLinks | gain_schedules | `Vec<GainSchedule>` | **NONE FOUND** |
| ControlAnalysisResult | plants | `Vec<PlantModel>` | main.rs:2425 |
| ControlAnalysisResult | controllers | `Vec<Controller>` | **NONE FOUND** |
| ControlAnalysisResult | sensors | `Vec<Sensor>` | main.rs:3106 |
| ControlAnalysisResult | actuators | `Vec<Actuator>` | **NONE FOUND** |
| ControlAnalysisResult | feedback_loops | `Vec<FeedbackLoop>` | **NONE FOUND** |
| ControlAnalysisResult | identified_models | `Vec<IdentifiedModel>` | **NONE FOUND** |
| ControlAnalysisResult | stability_analyses | `Vec<StabilityAnalysis>` | main.rs:2422 |
| ControlAnalysisResult | frequency_responses | `Vec<FrequencyResponseData>` | **NONE FOUND** |
| ControlAnalysisResult | simulation_results | `Vec<SimulationResult>` | **NONE FOUND** |
| ControlAnalysisResult | verification_results | `Vec<VerificationResult>` | main.rs:3067 |
| ControlAnalysisResult | designed_controllers | `Vec<Controller>` | **NONE FOUND** |
| ControlAnalysisResult | mpc_problems | `Vec<MPCProblem>` | **NONE FOUND** |
| ControlAnalysisResult | lqr_solutions | `Vec<LQRSolution>` | **NONE FOUND** |

## depth — 14 of 17 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| DepthStatedLinks | surface_of | `Vec<DepthSurfaceOf>` | **NONE FOUND** |
| DepthStatedLinks | cluster_volumes | `Vec<DepthClusterVolume>` | main.rs:2033 |
| DepthStatedLinks | mesh_sources | `Vec<DepthMeshSource>` | **NONE FOUND** |
| DepthStatedLinks | registrations | `Vec<DepthRegistration>` | **NONE FOUND** |
| DepthStatedLinks | cluster_normals | `Vec<DepthClusterNormal>` | **NONE FOUND** |
| DepthAnalysisResult | depth_maps | `Vec<DepthMap>` | **NONE FOUND** |
| DepthAnalysisResult | point_clusters | `Vec<PointCluster>` | main.rs:2035 |
| DepthAnalysisResult | extracted_planes | `Vec<ExtractedPlane>` | **NONE FOUND** |
| DepthAnalysisResult | reconstructed_meshes | `Vec<ReconstructedMesh>` | **NONE FOUND** |
| DepthAnalysisResult | surface_patches | `Vec<SurfacePatch>` | **NONE FOUND** |
| DepthAnalysisResult | occlusion_regions | `Vec<OcclusionRegion>` | **NONE FOUND** |
| DepthAnalysisResult | change_detections | `Vec<ChangeRegion>` | **NONE FOUND** |
| DepthAnalysisResult | classified_objects | `Vec<ClassifiedObject>` | **NONE FOUND** |
| DepthAnalysisResult | scene_understanding | `Option<SceneUnderstanding>` | **NONE FOUND** |
| DepthAnalysisResult | sensor_type | `Option<DepthSensorType>` | main.rs:250 |
| DepthAnalysisResult | scan_positions | `Vec<ScanPosition>` | **NONE FOUND** |
| DepthAnalysisResult | classification_labels | `Vec<LiDARClassLabel>` | **NONE FOUND** |

## dna — 0 of 4 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| DNAAnalysisResult | genes | `Vec<Gene>` | main.rs:2008 |
| DNAAnalysisResult | features | `Vec<SequenceFeature>` | genbank.rs:27 |
| DNAAnalysisResult | variants | `Vec<Variant>` | main.rs:1755 |
| DNAAnalysisResult | orfs | `Vec<ORF>` | main.rs:1343 |

## eeg — 0 of 5 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| EEGAnalysisResult | channels | `Vec<ChannelInfo>` | brainvision.rs:44 |
| EEGAnalysisResult | events | `Vec<EEGEvent>` | gdf.rs:56 |
| EEGAnalysisResult | band_powers | `Vec<BandPower>` | main.rs:1169 |
| EEGAnalysisResult | connectivity | `Option<ConnectivityMatrix>` | main.rs:1559 |
| EEGAnalysisResult | artifacts | `Vec<Artifact>` | main.rs:1288 |

## electromagnetic — 18 of 18 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| EMStatedLinks | obstructions | `Vec<EMObstruction>` | **NONE FOUND** |
| EMStatedLinks | pattern_of | `Vec<EMPatternOf>` | **NONE FOUND** |
| EMStatedLinks | envelopes | `Vec<EMEnvelope>` | **NONE FOUND** |
| EMStatedLinks | model_paths | `Vec<EMModelPath>` | **NONE FOUND** |
| EMStatedLinks | diffractions | `Vec<EMDiffraction>` | **NONE FOUND** |
| EMAnalysisResult | spectrum_snapshots | `Vec<SpectrumSnapshot>` | **NONE FOUND** |
| EMAnalysisResult | frequency_occupancy | `Vec<FrequencyBand>` | **NONE FOUND** |
| EMAnalysisResult | detected_signals | `Vec<DetectedSignal>` | **NONE FOUND** |
| EMAnalysisResult | unclassified_signals | `Vec<UnclassifiedSignal>` | **NONE FOUND** |
| EMAnalysisResult | emitters | `Vec<SignalEmitter>` | **NONE FOUND** |
| EMAnalysisResult | doa_estimates | `Vec<DoAEstimate>` | **NONE FOUND** |
| EMAnalysisResult | tdoa_localizations | `Vec<TDOALocalization>` | **NONE FOUND** |
| EMAnalysisResult | propagation_paths | `Vec<PropagationPath>` | **NONE FOUND** |
| EMAnalysisResult | coverage_maps | `Vec<CoverageMap>` | **NONE FOUND** |
| EMAnalysisResult | propagation_models | `Vec<PropagationModelResult>` | **NONE FOUND** |
| EMAnalysisResult | antenna_patterns | `Vec<AntennaPattern>` | **NONE FOUND** |
| EMAnalysisResult | interference_events | `Vec<InterferenceEvent>` | **NONE FOUND** |
| EMAnalysisResult | interference_sources | `Vec<InterferenceSource>` | **NONE FOUND** |

## geospatial — 13 of 19 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| GeoStatedLinks | versions | `Vec<GeoVersionChange>` | **NONE FOUND** |
| GeoStatedLinks | terrain_sources | `Vec<GeoTerrainSource>` | **NONE FOUND** |
| GeoAnalysisResult | locations | `Vec<GeoLocation>` | geometry.rs:1440 |
| GeoAnalysisResult | regions | `Vec<GeoRegion>` | geometry.rs:1476 |
| GeoAnalysisResult | routes | `Vec<GeoRoute>` | geometry.rs:1456 |
| GeoAnalysisResult | boundaries | `Vec<GeoBoundary>` | **NONE FOUND** |
| GeoAnalysisResult | pois | `Vec<PointOfInterest>` | geometry.rs:1430 |
| GeoAnalysisResult | trajectories | `Vec<GeoTrajectory>` | **NONE FOUND** |
| GeoAnalysisResult | terrain_models | `Vec<TerrainModel>` | **NONE FOUND** |
| GeoAnalysisResult | elevation_profiles | `Vec<ElevationProfile>` | **NONE FOUND** |
| GeoAnalysisResult | raster_layers | `Vec<RasterLayer>` | **NONE FOUND** |
| GeoAnalysisResult | topology | `Option<GeoTopology>` | **NONE FOUND** |
| GeoAnalysisResult | connectivity_graph | `Vec<RoadNetworkEdge>` | **NONE FOUND** |
| GeoAnalysisResult | coverage_areas | `Vec<CoverageArea>` | **NONE FOUND** |
| GeoAnalysisResult | viewsheds | `Vec<Viewshed>` | **NONE FOUND** |
| GeoAnalysisResult | flood_zones | `Vec<FloodZone>` | **NONE FOUND** |
| GeoAnalysisResult | change_regions | `Vec<GeoChangeRegion>` | **NONE FOUND** |
| GeoAnalysisResult | geocoded_places | `Vec<GeocodedPlace>` | main.rs:2450 |
| GeoAnalysisResult | data_sources | `Vec<String>` | main.rs:2450 |

## haptic — 18 of 21 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| HapticStatedLinks | slides | `Vec<HapticSlideOn>` | **NONE FOUND** |
| HapticStatedLinks | deformations | `Vec<HapticDeformsUnder>` | **NONE FOUND** |
| HapticAnalysisResult | contact_events | `Vec<ContactEvent>` | **NONE FOUND** |
| HapticAnalysisResult | contact_sequence | `Vec<ContactPhase>` | **NONE FOUND** |
| HapticAnalysisResult | pressure_maps | `Vec<PressureMap>` | **NONE FOUND** |
| HapticAnalysisResult | ft_sequence | `Vec<FTSample>` | main.rs:1717 |
| HapticAnalysisResult | force_profiles | `Vec<ForceProfile>` | main.rs:1738 |
| HapticAnalysisResult | torque_profiles | `Vec<TorqueProfile>` | **NONE FOUND** |
| HapticAnalysisResult | shear_force_vectors | `Vec<ShearVector>` | **NONE FOUND** |
| HapticAnalysisResult | slip_events | `Vec<SlipEvent>` | main.rs:1490 |
| HapticAnalysisResult | vibration_events | `Vec<VibrationEvent>` | **NONE FOUND** |
| HapticAnalysisResult | vibration_spectra | `Vec<VibrationSpectrum>` | **NONE FOUND** |
| HapticAnalysisResult | texture_descriptors | `Vec<TextureDescriptor>` | **NONE FOUND** |
| HapticAnalysisResult | texture_classification | `Option<TextureClassification>` | **NONE FOUND** |
| HapticAnalysisResult | compliance_model | `Option<ComplianceModelResult>` | **NONE FOUND** |
| HapticAnalysisResult | material_identification | `Vec<MaterialCandidate>` | **NONE FOUND** |
| HapticAnalysisResult | deformation_maps | `Vec<DeformationMap>` | **NONE FOUND** |
| HapticAnalysisResult | contact_geometry | `Option<ContactGeometry>` | **NONE FOUND** |
| HapticAnalysisResult | grip_analysis | `Option<GripAnalysis>` | **NONE FOUND** |
| GripAnalysis | contact_points | `Vec<ContactPoint>` | **NONE FOUND** |
| GripAnalysis | object_pose_estimate | `Option<ObjectPoseEstimate>` | **NONE FOUND** |

## hyperspectral — 12 of 17 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| HyperspectralAnalysisResult | temporal_observations | `Vec<DatedObservation>` | **NONE FOUND** |
| HyperspectralAnalysisResult | wavelengths_nm | `Vec<f32>` | main.rs:1510 |
| HyperspectralAnalysisResult | spectral_signatures | `Vec<SpectralSignature>` | main.rs:1509 |
| HyperspectralAnalysisResult | endmembers | `Vec<Endmember>` | **NONE FOUND** |
| HyperspectralAnalysisResult | unmixed_maps | `Vec<UnmixedMap>` | main.rs:2338 |
| HyperspectralAnalysisResult | materials | `Vec<MaterialComponent>` | main.rs:1066 |
| HyperspectralAnalysisResult | material_map | `Option<MaterialMap>` | **NONE FOUND** |
| HyperspectralAnalysisResult | chemical_maps | `Vec<ChemicalMap>` | **NONE FOUND** |
| HyperspectralAnalysisResult | chemical_components | `Vec<ChemicalComponent>` | **NONE FOUND** |
| HyperspectralAnalysisResult | vegetation_indices | `Vec<SpectralIndexResult>` | **NONE FOUND** |
| HyperspectralAnalysisResult | vegetation_health | `Option<VegetationHealthMap>` | **NONE FOUND** |
| HyperspectralAnalysisResult | plant_stress_indicators | `Vec<PlantStressIndicator>` | **NONE FOUND** |
| HyperspectralAnalysisResult | anomaly_map | `Option<AnomalyMap>` | main.rs:2431 |
| HyperspectralAnalysisResult | anomaly_pixels | `Vec<AnomalyPixel>` | **NONE FOUND** |
| HyperspectralAnalysisResult | land_cover_map | `Option<LandCoverMap>` | **NONE FOUND** |
| HyperspectralAnalysisResult | classified_classes | `Vec<LandCoverClass>` | **NONE FOUND** |
| HyperspectralAnalysisResult | bad_band_mask | `Vec<u32>` | **NONE FOUND** |

## image — 7 of 8 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| ImageAnalysisResult | objects | `Vec<DetectedObject>` | **NONE FOUND** |
| ImageAnalysisResult | regions | `Vec<ImageRegion>` | **NONE FOUND** |
| ImageAnalysisResult | text_regions | `Vec<TextRegion>` | **NONE FOUND** |
| ImageAnalysisResult | faces | `Vec<DetectedFace>` | **NONE FOUND** |
| ImageAnalysisResult | dominant_colors | `Vec<Color>` | main.rs:1408 |
| CompositionAnalysis | focal_points | `Vec<FocalPoint>` | **NONE FOUND** |
| CompositionAnalysis | leading_lines | `Vec<LeadingLine>` | **NONE FOUND** |
| CompositionAnalysis | depth_layers | `Vec<DepthLayer>` | **NONE FOUND** |

## kinematics — 11 of 22 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| KinematicsAnalysisResult | kinematic_chains | `Vec<KinematicChain>` | main.rs:2324 |
| KinematicsAnalysisResult | joints | `Vec<Joint>` | bvh.rs:14 |
| KinematicsAnalysisResult | links | `Vec<Link>` | main.rs:1482 |
| KinematicsAnalysisResult | end_effectors | `Vec<EndEffector>` | **NONE FOUND** |
| KinematicsAnalysisResult | workspace_volumes | `Vec<WorkspaceVolume>` | **NONE FOUND** |
| KinematicsAnalysisResult | reachable_poses | `Vec<ReachablePose>` | **NONE FOUND** |
| KinematicsAnalysisResult | singularities | `Vec<SingularityPoint>` | **NONE FOUND** |
| KinematicsAnalysisResult | gait_cycles | `Vec<GaitCycle>` | main.rs:2394 |
| KinematicsAnalysisResult | gait_phases | `Vec<GaitPhase>` | main.rs:2395 |
| KinematicsAnalysisResult | step_events | `Vec<StepEvent>` | main.rs:2381 |
| KinematicsAnalysisResult | ground_reaction_forces | `Vec<GRFData>` | **NONE FOUND** |
| KinematicsAnalysisResult | body_segments | `Vec<BodySegment>` | main.rs:2434 |
| KinematicsAnalysisResult | muscle_groups | `Vec<MuscleGroup>` | main.rs:2449 |
| KinematicsAnalysisResult | joint_moments | `Vec<JointMoment>` | **NONE FOUND** |
| KinematicsAnalysisResult | center_of_mass_trajectory | `Vec<COMPoint>` | **NONE FOUND** |
| KinematicsAnalysisResult | mechanism_links | `Vec<MechanismLink>` | main.rs:1469 |
| KinematicsAnalysisResult | mechanism_joints | `Vec<MechanismJoint>` | main.rs:1470 |
| KinematicsAnalysisResult | transmission_ratios | `Vec<TransmissionRatio>` | **NONE FOUND** |
| KinematicsAnalysisResult | urdf_transmissions | `Vec<serde_json::Value>` | main.rs:2177 |
| KinematicsAnalysisResult | bio_mech_mappings | `Vec<BioMechMapping>` | **NONE FOUND** |
| KinematicsAnalysisResult | planned_trajectories | `Vec<PlannedTrajectory>` | **NONE FOUND** |
| KinematicsAnalysisResult | grf_sites | `Vec<GrfSite>` | **NONE FOUND** |

## math — 9 of 10 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| ProofAnalysis | steps | `Vec<ProofStep>` | **NONE FOUND** |
| ProofAnalysis | axioms_used | `Vec<Axiom>` | **NONE FOUND** |
| ProofAnalysis | theorems_used | `Vec<TheoremReference>` | **NONE FOUND** |
| ProofAnalysis | definitions_used | `Vec<Definition>` | **NONE FOUND** |
| ProofAnalysis | gaps | `Vec<ProofGap>` | **NONE FOUND** |
| ProofAnalysis | scope_tree | `Option<ScopeTree>` | **NONE FOUND** |
| ProofAnalysis | dependencies | `Vec<StepDependency>` | **NONE FOUND** |
| ProofAnalysis | content_keywords | `Vec<String>` | **NONE FOUND** |
| MathAnalysisResult | parse_result | `Option<ParseResult>` | main.rs:1475 |
| MathAnalysisResult | proof_analysis | `Option<ProofAnalysis>` | **NONE FOUND** |

## network — 17 of 24 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| NetworkAnalysisResult | hosts | `Vec<NetworkHost>` | main.rs:2059 |
| NetworkAnalysisResult | subnets | `Vec<Subnet>` | **NONE FOUND** |
| NetworkAnalysisResult | routers | `Vec<Router>` | **NONE FOUND** |
| NetworkAnalysisResult | switches | `Vec<Switch>` | **NONE FOUND** |
| NetworkAnalysisResult | firewalls | `Vec<FirewallDevice>` | **NONE FOUND** |
| NetworkAnalysisResult | load_balancers | `Vec<LoadBalancer>` | **NONE FOUND** |
| NetworkAnalysisResult | wireless_aps | `Vec<WirelessAP>` | **NONE FOUND** |
| NetworkAnalysisResult | services | `Vec<NetworkService>` | **NONE FOUND** |
| NetworkAnalysisResult | service_dependencies | `Vec<ServiceDependency>` | **NONE FOUND** |
| NetworkAnalysisResult | flow_paths | `Vec<FlowPath>` | main.rs:2050 |
| NetworkAnalysisResult | top_talkers | `Vec<TopTalker>` | **NONE FOUND** |
| NetworkAnalysisResult | protocol_distribution | `Vec<ProtocolStat>` | **NONE FOUND** |
| NetworkAnalysisResult | routing_entries | `Vec<RoutingEntry>` | main.rs:2072 |
| NetworkAnalysisResult | encapsulations | `Vec<Encapsulation>` | main.rs:2066 |
| NetworkAnalysisResult | as_paths | `Vec<ASPath>` | main.rs:2073 |
| NetworkAnalysisResult | bgp_peers | `Vec<BGPPeer>` | **NONE FOUND** |
| NetworkAnalysisResult | vlans | `Vec<VLAN>` | **NONE FOUND** |
| NetworkAnalysisResult | security_zones | `Vec<SecurityZone>` | **NONE FOUND** |
| NetworkAnalysisResult | network_segments | `Vec<NetworkSegment>` | **NONE FOUND** |
| NetworkAnalysisResult | resilience_metrics | `Option<ResilienceMetrics>` | main.rs:2548 |
| NetworkAnalysisResult | anomalies | `Vec<NetworkAnomaly>` | main.rs:2608 |
| NetworkAnalysisResult | cloud_vpcs | `Vec<CloudVPC>` | **NONE FOUND** |
| NetworkAnalysisResult | overlay_networks | `Vec<OverlayNetwork>` | **NONE FOUND** |
| NetworkAnalysisResult | kubernetes_services | `Vec<K8sService>` | **NONE FOUND** |

## proteomics — 16 of 30 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| ProteomicsAnalysisResult | proteins | `Vec<Protein>` | main.rs:1630 |
| ProteomicsAnalysisResult | protein_isoforms | `Vec<ProteinIsoform>` | **NONE FOUND** |
| ProteomicsAnalysisResult | structures | `Vec<ProteinStructure>` | main.rs:2525 |
| ProteomicsAnalysisResult | domains | `Vec<ProteinDomain>` | main.rs:1635 |
| ProteomicsAnalysisResult | active_sites | `Vec<ActiveSite>` | main.rs:1637 |
| ProteomicsAnalysisResult | binding_sites | `Vec<BindingSite>` | main.rs:1638 |
| ProteomicsAnalysisResult | structural_motifs | `Vec<StructuralMotif>` | main.rs:1636 |
| ProteomicsAnalysisResult | secondary_structure_regions | `Vec<SecondaryStructureRegion>` | main.rs:2529 |
| ProteomicsAnalysisResult | ptms | `Vec<PostTranslationalModification>` | main.rs:1650 |
| ProteomicsAnalysisResult | glycosylation_sites | `Vec<GlycosylationSite>` | main.rs:1644 |
| ProteomicsAnalysisResult | ubiquitination_sites | `Vec<UbiquitinationSite>` | **NONE FOUND** |
| ProteomicsAnalysisResult | cleavage_sites | `Vec<CleavageSite>` | **NONE FOUND** |
| ProteomicsAnalysisResult | disulfide_bonds | `Vec<DisulfideBond>` | main.rs:1639 |
| ProteomicsAnalysisResult | signal_peptides | `Vec<SignalPeptide>` | main.rs:1640 |
| ProteomicsAnalysisResult | protein_protein_interactions | `Vec<ProteinProteinInteraction>` | **NONE FOUND** |
| ProteomicsAnalysisResult | protein_dna_interactions | `Vec<ProteinDNAInteraction>` | **NONE FOUND** |
| ProteomicsAnalysisResult | protein_ligand_interactions | `Vec<ProteinLigandInteraction>` | **NONE FOUND** |
| ProteomicsAnalysisResult | complexes | `Vec<ProteinComplex>` | **NONE FOUND** |
| ProteomicsAnalysisResult | expression_data | `Vec<ProteinExpression>` | main.rs:1675 |
| ProteomicsAnalysisResult | differential_expression | `Vec<DifferentialExpression>` | **NONE FOUND** |
| ProteomicsAnalysisResult | go_terms | `Vec<GOTermAnnotation>` | main.rs:1658 |
| ProteomicsAnalysisResult | pathway_memberships | `Vec<PathwayMembership>` | **NONE FOUND** |
| ProteomicsAnalysisResult | enzyme_activities | `Vec<EnzymeActivity>` | **NONE FOUND** |
| ProteomicsAnalysisResult | subcellular_locations | `Vec<SubcellularLocation>` | main.rs:1662 |
| ProteomicsAnalysisResult | sequence_alignments | `Vec<SequenceAlignment>` | **NONE FOUND** |
| ProteomicsAnalysisResult | orthologs | `Vec<OrthologRelation>` | **NONE FOUND** |
| ProteomicsAnalysisResult | paralog_clusters | `Vec<ParalogCluster>` | **NONE FOUND** |
| ProteomicsAnalysisResult | ms_identifications | `Vec<MSIdentification>` | **NONE FOUND** |
| ProteomicsAnalysisResult | ms_quantifications | `Vec<MSQuantification>` | **NONE FOUND** |
| ProteomicsAnalysisResult | peptide_evidence | `Vec<PeptideEvidence>` | **NONE FOUND** |

## radar — 15 of 18 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| RadarStatedLinks | detections | `Vec<RadarDetectionLink>` | **NONE FOUND** |
| RadarStatedLinks | lineage | `Vec<RadarLineage>` | **NONE FOUND** |
| RadarStatedLinks | images_of | `Vec<RadarImageOf>` | **NONE FOUND** |
| RadarAnalysisResult | operating_mode | `Option<RadarOperatingMode>` | **NONE FOUND** |
| RadarAnalysisResult | polarizations | `Vec<Polarization>` | **NONE FOUND** |
| RadarAnalysisResult | range_doppler_map | `Option<RangeDopplerMap>` | **NONE FOUND** |
| RadarAnalysisResult | sar_images | `Vec<SARImageResult>` | **NONE FOUND** |
| RadarAnalysisResult | pulse_compressed_profiles | `Vec<RangeProfile>` | main.rs:3136 |
| RadarAnalysisResult | targets | `Vec<RadarTarget>` | main.rs:2774 |
| RadarAnalysisResult | target_tracks | `Vec<TargetTrack>` | **NONE FOUND** |
| RadarAnalysisResult | clutter_regions | `Vec<ClutterRegion>` | **NONE FOUND** |
| RadarAnalysisResult | weather_patterns | `Vec<WeatherPattern>` | main.rs:2692 |
| RadarAnalysisResult | precipitation_cells | `Vec<PrecipitationCell>` | **NONE FOUND** |
| RadarAnalysisResult | material_signatures | `Vec<RadarMaterialSignature>` | **NONE FOUND** |
| RadarAnalysisResult | polarimetric_decompositions | `Vec<PolarimetricDecomposition>` | **NONE FOUND** |
| RadarAnalysisResult | velocity_vectors | `Vec<VelocityVector>` | **NONE FOUND** |
| RadarAnalysisResult | point_cloud_3d | `Vec<RadarPoint3D>` | **NONE FOUND** |
| RadarAnalysisResult | platform_data | `Option<PlatformData>` | **NONE FOUND** |

## sonar — 18 of 21 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| SonarStatedLinks | echo_detections | `Vec<SonarEchoLink>` | **NONE FOUND** |
| SonarStatedLinks | velocities | `Vec<SonarVelocity>` | **NONE FOUND** |
| SonarStatedLinks | beamforming | `Vec<SonarBeamforming>` | **NONE FOUND** |
| SonarStatedLinks | shadows | `Vec<SonarShadow>` | **NONE FOUND** |
| SonarStatedLinks | ray_paths | `Vec<SonarRayPath>` | **NONE FOUND** |
| SonarStatedLinks | scatterers | `Vec<SonarScatterer>` | **NONE FOUND** |
| SonarAnalysisResult | sound_speed_profile | `Vec<(f32, f32)>` | **NONE FOUND** |
| SonarAnalysisResult | sonar_type | `Option<SonarType>` | main.rs:213 |
| SonarAnalysisResult | echo_returns | `Vec<SonarEcho>` | **NONE FOUND** |
| SonarAnalysisResult | targets | `Vec<SonarTarget>` | **NONE FOUND** |
| SonarAnalysisResult | clutter_echoes | `Vec<ClutterEcho>` | **NONE FOUND** |
| SonarAnalysisResult | bathymetry | `Option<BathymetryData>` | main.rs:2080 |
| SonarAnalysisResult | acoustic_signatures | `Vec<AcousticSignature>` | **NONE FOUND** |
| SonarAnalysisResult | sub_bottom_layers | `Vec<SubBottomLayer>` | **NONE FOUND** |
| SonarAnalysisResult | subsurface_features | `Vec<SubsurfaceFeature>` | **NONE FOUND** |
| SonarAnalysisResult | biological_detections | `Vec<BiologicalDetection>` | **NONE FOUND** |
| SonarAnalysisResult | fish_school_detections | `Vec<FishSchool>` | **NONE FOUND** |
| SonarAnalysisResult | current_vectors | `Vec<AcousticCurrentVector>` | **NONE FOUND** |
| SonarAnalysisResult | acoustic_point_cloud | `Vec<AcousticPoint3D>` | **NONE FOUND** |
| SonarAnalysisResult | propagation_model | `Option<PropagationModel>` | main.rs:2135 |
| SonarAnalysisResult | platform_data | `Option<SonarPlatformData>` | **NONE FOUND** |

## sound — 13 of 16 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| SoundAnalysisResult | sound_events | `Vec<SoundEvent>` | main.rs:2259 |
| SoundAnalysisResult | background_events | `Vec<BackgroundSoundEvent>` | **NONE FOUND** |
| SoundAnalysisResult | vocalizations | `Vec<Vocalization>` | **NONE FOUND** |
| SoundAnalysisResult | vocalization_units | `Vec<VocalizationUnit>` | **NONE FOUND** |
| SoundAnalysisResult | species_detections | `Vec<SpeciesDetection>` | **NONE FOUND** |
| SoundAnalysisResult | individual_identifications | `Vec<IndividualID>` | **NONE FOUND** |
| SoundAnalysisResult | acoustic_signatures | `Vec<AcousticSignature>` | **NONE FOUND** |
| SoundAnalysisResult | echolocation_pulses | `Vec<EcholocationPulse>` | **NONE FOUND** |
| SoundAnalysisResult | echolocation_sequences | `Vec<EcholocationSequence>` | **NONE FOUND** |
| SoundAnalysisResult | source_localizations | `Vec<SourceLocalization>` | **NONE FOUND** |
| SoundAnalysisResult | propagation_paths | `Vec<AcousticPropagationPath>` | **NONE FOUND** |
| SoundAnalysisResult | acoustic_scene | `Option<AcousticScene>` | **NONE FOUND** |
| SoundAnalysisResult | ambient_noise_profile | `Option<AmbientNoiseProfile>` | **NONE FOUND** |
| SoundAnalysisResult | soundscape_indices | `Vec<SoundscapeIndex>` | **NONE FOUND** |
| SoundAnalysisResult | recording | `Option<RawWaveform>` | main.rs:2259 |
| SoundAnalysisResult | modulations | `Vec<EventModulation>` | main.rs:2248 |

## text — 0 of 6 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| TextAnalysisResult | entities | `Vec<Entity>` | main.rs:4829 |
| TextAnalysisResult | topics | `Vec<Topic>` | main.rs:96 |
| TextAnalysisResult | keywords | `Vec<Keyword>` | main.rs:95 |
| TextAnalysisResult | sentiment | `Option<Sentiment>` | main.rs:5379 |
| SentenceAnalysis | relationships | `Vec<ChunkGrammarRelationship>` | main.rs:449 |
| SentenceAnalysis | sentiment | `Option<SentimentInfo>` | main.rs:5379 |

## thermal — 16 of 19 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| ThermalStatedLinks | bridges | `Vec<ThermalBridge>` | **NONE FOUND** |
| ThermalStatedLinks | flux_through | `Vec<ThermalFluxThrough>` | **NONE FOUND** |
| ThermalStatedLinks | adjacent_cold | `Vec<ThermalColdAdjacency>` | **NONE FOUND** |
| ThermalAnalysisResult | geo_extent | `Option<GeoExtent>` | **NONE FOUND** |
| ThermalAnalysisResult | sensor_info | `Option<ThermalSensor>` | **NONE FOUND** |
| ThermalAnalysisResult | temperature_histogram | `Vec<(f32, u32)>` | **NONE FOUND** |
| ThermalAnalysisResult | hotspots | `Vec<ThermalHotspot>` | **NONE FOUND** |
| ThermalAnalysisResult | coldspots | `Vec<ThermalColdspot>` | **NONE FOUND** |
| ThermalAnalysisResult | thermal_gradients | `Vec<ThermalGradient>` | **NONE FOUND** |
| ThermalAnalysisResult | isothermal_contours | `Vec<IsothermalContour>` | **NONE FOUND** |
| ThermalAnalysisResult | material_zones | `Vec<ThermalMaterialZone>` | **NONE FOUND** |
| ThermalAnalysisResult | emissivity_map | `Option<EmissivityMap>` | main.rs:1931 |
| ThermalAnalysisResult | land_surface_temp | `Option<LandSurfaceTemp>` | **NONE FOUND** |
| ThermalAnalysisResult | anomalies | `Vec<ThermalAnomaly>` | main.rs:1168 |
| ThermalAnalysisResult | temporal_frames | `Vec<ThermalFrameSummary>` | **NONE FOUND** |
| ThermalAnalysisResult | temporal_trends | `Vec<TemporalTrend>` | **NONE FOUND** |
| ThermalAnalysisResult | heat_flux_map | `Option<HeatFluxMap>` | main.rs:2039 |
| ThermalAnalysisResult | heat_sources | `Vec<HeatSource>` | **NONE FOUND** |
| ThermalAnalysisResult | biological_signatures | `Vec<BiologicalThermalSignature>` | **NONE FOUND** |

## video — 4 of 8 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| VideoAnalysisResult | scenes | `Vec<Scene>` | main.rs:886 |
| VideoAnalysisResult | shots | `Vec<Shot>` | **NONE FOUND** |
| VideoAnalysisResult | keyframes | `Vec<Keyframe>` | main.rs:1316 |
| VideoAnalysisResult | object_tracks | `Vec<ObjectTrack>` | **NONE FOUND** |
| VideoAnalysisResult | audio_analysis | `Option<AudioAnalysis>` | main.rs:1116 |
| AudioAnalysis | speech_segments | `Vec<AudioSegment>` | **NONE FOUND** |
| AudioAnalysis | music_segments | `Vec<AudioSegment>` | **NONE FOUND** |
| AudioAnalysis | silence_segments | `Vec<AudioSegment>` | main.rs:1338 |
