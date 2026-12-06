# Producers: graph inputs that nothing fills

A builder can only emit an edge if some code (or the caller of `CreateGraph`) fills the list it reads. For each list field of each modality's analysis structure, this table says
whether a TEXT SEARCH finds code inside that crate that fills it. "NONE FOUND" means: a reader, detector or tool is the next piece of work (or the field is meant to come from a
caller / model). The search can miss producers built in unusual ways, and "found" does not mean it works.

**"only from an analysis action result"** (2026-12-03): the list is filled in the `analysis` an analysis action returns, when that action is run and succeeds; nothing reads it from a linked file,
and no step creates a graph from it automatically. In chemistry, `molecules` / `reactions`, and in math, `parse_result` / `proof_analysis`, are carried the same way (the scan cannot see them).
Audio (Transcribe, Diarize, AnalyzeMusic, DetectEvents), image (ArtStudy) and video (DetectScenes, TrackObjects) results are carried inside an analysis MEASURED from the same media.

**Important:** a reader that builds a graph DIRECTLY (KGML, SBML, BioPAX, GMT, network dumps, interaction lists, OrthoXML, GFF3 …) does not fill these lists at all; its edges appear through that
reader even where this table says NONE FOUND for the same modality.

Hand-checked notes on the newest relationship fields are in `docs/TO_EMIT_NEXT_ALL_2026-12-02.md` §E, §F, F.1, F.2.

## Verdicts for the unfilled lists
One verdict for every graph input list that has no producer (written 2026-12-03). These are ASSESSMENTS from what each field means and which readers exist; they were NOT proven against sample files. `gen_handoff.py` joins them to its scan and names any list that has none here.

| kind | lists |
|---|---|
| FORMAT | 101 |
| COMPUTE | 94 |
| STATED | 51 |
| MODEL | 34 |
| EXTERNAL | 8 |

```
FORMAT  a file format states it: write or extend a native reader (the note names where it is stated)
COMPUTE computable from data the crate already reads: write the algorithm; its settings must be stated by the caller, and it needs data to check it against
MODEL   recognition or judgement: needs a trained model or a judged call site (rules only nominate)
STATED  only the caller, a person, an experiment or an instrument log states it: pass it in `analysis`; a file reader only if a file that carries it is chosen
EXTERNAL needs a database or engine that is the owner's decision to add
```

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
| ThreeDAnalysisResult | bones | `Vec<BoneInfo>` | main.rs:2849 |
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

### 3D: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| vertex_weights | FORMAT | glTF extensions / nodes (KHR_lights_punctual, cameras, skins, morph weights, extras); extend the glTF reader |
| shader_textures | FORMAT | glTF extensions / nodes (KHR_lights_punctual, cameras, skins, morph weights, extras); extend the glTF reader |
| nla_blends | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| collections | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| curves | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| surfaces | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| volumes | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| metaballs | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| grease_pencil_layers | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| armatures | FORMAT | glTF extensions / nodes (KHR_lights_punctual, cameras, skins, morph weights, extras); extend the glTF reader |
| constraints | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| vertex_groups | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| actions | FORMAT | glTF extensions / nodes (KHR_lights_punctual, cameras, skins, morph weights, extras); extend the glTF reader |
| fcurves | FORMAT | glTF extensions / nodes (KHR_lights_punctual, cameras, skins, morph weights, extras); extend the glTF reader |
| drivers | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| nla_tracks | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| modifiers | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| geometry_node_trees | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| rigid_bodies | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| soft_bodies | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| cloth_sims | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| fluid_domains | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| smoke_domains | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| particle_systems | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| hair_systems | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| force_fields | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| dynamic_paint_surfaces | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| physics_caches | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| shader_nodes | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| textures | FORMAT | glTF extensions / nodes (KHR_lights_punctual, cameras, skins, morph weights, extras); extend the glTF reader |
| lights | FORMAT | glTF extensions / nodes (KHR_lights_punctual, cameras, skins, morph weights, extras); extend the glTF reader |
| cameras | FORMAT | glTF extensions / nodes (KHR_lights_punctual, cameras, skins, morph weights, extras); extend the glTF reader |
| speakers | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| render_settings | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| render_layers | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| compositor_trees | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| vse_strips | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| motion_tracks | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| tracking_markers | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| solved_cameras | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |
| spatial_relationships | COMPUTE | from vertex positions: bounds overlap / containment / distance with a caller-stated tolerance |
| id_properties | FORMAT | glTF extensions / nodes (KHR_lights_punctual, cameras, skins, morph weights, extras); extend the glTF reader |
| custom_attributes | FORMAT | glTF extensions / nodes (KHR_lights_punctual, cameras, skins, morph weights, extras); extend the glTF reader |
| libraries | FORMAT | stated only by .blend: needs a native .blend reader or a stated export from Blender |

## BCI — 16 of 24 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| BCIStatedLinks | regions | `Vec<BCIRegion>` | **NONE FOUND** |
| BCIStatedLinks | region_connections | `Vec<BCIRegionConnection>` | **NONE FOUND** |
| BCIStatedLinks | tuning | `Vec<BCITuning>` | **NONE FOUND** |
| BCIStatedLinks | phase_locking | `Vec<BCIPhaseLock>` | **NONE FOUND** |
| BCIStatedLinks | error_ties | `Vec<BCIErrorTie>` | **NONE FOUND** |
| BCIStatedLinks | state_features | `Vec<BCIStateFeatures>` | **NONE FOUND** |
| BCIStatedLinks | actions | `Vec<BCIAction>` | **NONE FOUND** |
| BCIAnalysisResult | paradigm | `Option<BCIParadigm>` | main.rs:99 |
| BCIAnalysisResult | neural_signals | `Vec<NeuralSignal>` | **NONE FOUND** |
| BCIAnalysisResult | spike_units | `Vec<SpikeUnit>` | main.rs:2194 |
| BCIAnalysisResult | spike_trains | `Vec<SpikeTrain>` | **NONE FOUND** |
| BCIAnalysisResult | lfp_bands | `Vec<LFPBand>` | **NONE FOUND** |
| BCIAnalysisResult | motor_imagery_epochs | `Vec<MotorImageryEpoch>` | **NONE FOUND** |
| BCIAnalysisResult | decoded_motor_outputs | `Vec<DecodedMotorOutput>` | only from an analysis action result, main.rs:2114 |
| BCIAnalysisResult | csp_components | `Vec<CSPComponent>` | **NONE FOUND** |
| BCIAnalysisResult | p300_responses | `Vec<P300Response>` | only from an analysis action result, main.rs:2115 |
| BCIAnalysisResult | ssvep_responses | `Vec<SSVEPResponse>` | only from an analysis action result, main.rs:2116 |
| BCIAnalysisResult | erp_components | `Vec<ERPComponent>` | **NONE FOUND** |
| BCIAnalysisResult | cognitive_states | `Vec<CognitiveStateEstimate>` | only from an analysis action result, main.rs:2117 |
| BCIAnalysisResult | bci_commands | `Vec<BCICommand>` | only from an analysis action result, main.rs:2118 |
| BCIAnalysisResult | decoder_calibration | `Option<DecoderCalibration>` | only from an analysis action result, main.rs:2119 |
| BCIAnalysisResult | feedback_events | `Vec<FeedbackEvent>` | **NONE FOUND** |
| BCIAnalysisResult | electrode_labels | `Vec<String>` | **NONE FOUND** |
| BCIAnalysisResult | impedances_kohm | `Vec<f32>` | **NONE FOUND** |

### BCI: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| regions | STATED | experiment design / montage / subject log |
| region_connections | STATED | experiment design / montage / subject log |
| tuning | COMPUTE | from epochs and labels the caller states (CSP, ERP averaging, tuning curves, phase locking, features) |
| phase_locking | COMPUTE | from epochs and labels the caller states (CSP, ERP averaging, tuning curves, phase locking, features) |
| error_ties | STATED | experiment design / montage / subject log |
| state_features | COMPUTE | from epochs and labels the caller states (CSP, ERP averaging, tuning curves, phase locking, features) |
| actions | STATED | experiment design / montage / subject log |
| neural_signals | FORMAT | EDF+ / BDF annotations, BrainVision or NWB carry channel names, spike times and band signals |
| spike_trains | FORMAT | EDF+ / BDF annotations, BrainVision or NWB carry channel names, spike times and band signals |
| lfp_bands | FORMAT | EDF+ / BDF annotations, BrainVision or NWB carry channel names, spike times and band signals |
| motor_imagery_epochs | FORMAT | EDF+ / BDF annotations, BrainVision or NWB carry channel names, spike times and band signals |
| csp_components | COMPUTE | from epochs and labels the caller states (CSP, ERP averaging, tuning curves, phase locking, features) |
| erp_components | COMPUTE | from epochs and labels the caller states (CSP, ERP averaging, tuning curves, phase locking, features) |
| feedback_events | STATED | experiment design / montage / subject log |
| electrode_labels | STATED | experiment design / montage / subject log |
| impedances_kohm | STATED | experiment design / montage / subject log |

## CAD — 10 of 22 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| CADAnalysisResult | parts | `Vec<PartInfo>` | main.rs:1994 |
| CADAnalysisResult | assemblies | `Vec<AssemblyInfo>` | **NONE FOUND** |
| CADAnalysisResult | components | `Vec<ComponentInstance>` | **NONE FOUND** |
| CADAnalysisResult | features | `Vec<FeatureInfo>` | main.rs:2702 |
| CADAnalysisResult | sketches | `Vec<SketchInfo>` | **NONE FOUND** |
| CADAnalysisResult | bodies | `Vec<SolidBodyInfo>` | main.rs:2652 |
| CADAnalysisResult | faces | `Vec<FaceInfo>` | brep.rs:98 |
| CADAnalysisResult | edges | `Vec<CADEdgeInfo>` | iges.rs:36 |
| CADAnalysisResult | vertices | `Vec<VertexInfo>` | iges.rs:31 |
| CADAnalysisResult | assembly_constraints | `Vec<AssemblyConstraint>` | **NONE FOUND** |
| CADAnalysisResult | sketch_constraints | `Vec<SketchConstraint>` | fcstd.rs:52 |
| CADAnalysisResult | parametric_relations | `Vec<ParametricRelation>` | main.rs:2716 |
| CADAnalysisResult | dimensions | `Vec<DimensionInfo>` | **NONE FOUND** |
| CADAnalysisResult | tolerances | `Vec<ToleranceInfo>` | main.rs:2672 |
| CADAnalysisResult | tolerance_chains | `Vec<StatedToleranceChain>` | **NONE FOUND** |
| CADAnalysisResult | gdt_frames | `Vec<GDTFrame>` | main.rs:2673 |
| CADAnalysisResult | drawing_views | `Vec<DrawingView>` | **NONE FOUND** |
| CADAnalysisResult | drawing_annotations | `Vec<DrawingAnnotation>` | **NONE FOUND** |
| CADAnalysisResult | materials | `Vec<CADMaterial>` | **NONE FOUND** |
| CADAnalysisResult | mass_properties | `Vec<MassProperties>` | main.rs:2213 |
| CADAnalysisResult | bom_entries | `Vec<BOMEntry>` | only from an analysis action result, main.rs:2064 |
| CADAnalysisResult | deformations | `Vec<StatedDeformation>` | **NONE FOUND** |

### CAD: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| assemblies | FORMAT | STEP AP203 / AP214 / AP242 product structure, PMI and materials; extend the STEP reader |
| components | FORMAT | STEP AP203 / AP214 / AP242 product structure, PMI and materials; extend the STEP reader |
| sketches | FORMAT | stated by native CAD / drawing files (FCStd sketches and TechDraw pages, DXF) |
| assembly_constraints | FORMAT | STEP AP203 / AP214 / AP242 product structure, PMI and materials; extend the STEP reader |
| dimensions | FORMAT | STEP AP203 / AP214 / AP242 product structure, PMI and materials; extend the STEP reader |
| tolerance_chains | FORMAT | STEP AP203 / AP214 / AP242 product structure, PMI and materials; extend the STEP reader |
| drawing_views | FORMAT | stated by native CAD / drawing files (FCStd sketches and TechDraw pages, DXF) |
| drawing_annotations | FORMAT | stated by native CAD / drawing files (FCStd sketches and TechDraw pages, DXF) |
| materials | FORMAT | STEP AP203 / AP214 / AP242 product structure, PMI and materials; extend the STEP reader |
| deformations | EXTERNAL | results of a structural solver |

## IMU — 1 of 8 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| IMUAnalysisResult | calibration | `Option<IMUCalibration>` | main.rs:2637 |
| IMUAnalysisResult | ahrs_output | `Option<AHRSOutput>` | main.rs:2253 |
| IMUAnalysisResult | trajectory | `Option<TrajectoryEstimate>` | main.rs:2260 |
| IMUAnalysisResult | motion_classification | `Option<MotionClassificationResult>` | main.rs:2265 |
| IMUAnalysisResult | imu_events | `Vec<IMUEvent>` | main.rs:2581 |
| IMUAnalysisResult | shock_events | `Vec<ShockEvent>` | **NONE FOUND** |
| IMUAnalysisResult | vibration_spectra | `Vec<IMUVibrationSpectrum>` | only from an analysis action result, main.rs:2075 |
| IMUAnalysisResult | joint_angle_estimates | `Vec<JointAngleEstimate>` | main.rs:2706 |

### IMU: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| shock_events | COMPUTE | threshold crossings on acceleration; the threshold must be stated |

## audio — 5 of 15 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| AudioAnalysisResult | segments | `Vec<AudioSegment>` | main.rs:2378 |
| AudioAnalysisResult | speakers | `Vec<Speaker>` | main.rs:1055 |
| AudioAnalysisResult | transcription | `Option<Transcription>` | main.rs:1054 |
| AudioAnalysisResult | music_analysis | `Option<MusicAnalysis>` | main.rs:1056 |
| AudioAnalysisResult | audio_events | `Vec<AudioEvent>` | main.rs:1057 |
| AudioAnalysisResult | spectrogram | `Option<SpectrogramGrid>` | main.rs:2543 |
| MusicAnalysis | beats | `Vec<f32>` | main.rs:2066 |
| MusicAnalysis | downbeats | `Vec<f32>` | **NONE FOUND** |
| MusicAnalysis | sections | `Vec<MusicSection>` | main.rs:2125 |
| MusicAnalysis | chords | `Vec<ChordEvent>` | main.rs:2121 |
| MusicAnalysis | melody | `Option<MelodyAnalysis>` | **NONE FOUND** |
| MusicAnalysis | genre | `Option<GenreClassification>` | **NONE FOUND** |
| MusicAnalysis | instruments | `Vec<InstrumentDetection>` | **NONE FOUND** |
| MusicAnalysis | energy_curve | `Vec<(f32, f32)>` | main.rs:2160 |
| MusicAnalysis | valence_curve | `Vec<(f32, f32)>` | **NONE FOUND** |

### audio: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| downbeats | COMPUTE | pitch and beat tracking over the decoded samples (shared/acoustics.rs) |
| melody | COMPUTE | pitch and beat tracking over the decoded samples (shared/acoustics.rs) |
| genre | MODEL | speaker, genre, instrument and affect recognition |
| instruments | MODEL | speaker, genre, instrument and affect recognition |
| valence_curve | MODEL | speaker, genre, instrument and affect recognition |

## biology — 24 of 28 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| BiologyAnalysisResult | pathways | `Vec<BiologicalPathway>` | only from an analysis action result, main.rs:2527 |
| BiologyAnalysisResult | pathway_interactions | `Vec<PathwayInteraction>` | **NONE FOUND** |
| BiologyAnalysisResult | metabolites | `Vec<Metabolite>` | **NONE FOUND** |
| BiologyAnalysisResult | metabolic_reactions | `Vec<MetabolicReaction>` | **NONE FOUND** |
| BiologyAnalysisResult | regulatory_elements | `Vec<RegulatoryElement>` | **NONE FOUND** |
| BiologyAnalysisResult | transcription_factors | `Vec<TranscriptionFactor>` | main.rs:2860 |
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
| BiologyAnalysisResult | species_detected | `Vec<SpeciesRecord>` | main.rs:2775 |
| BiologyAnalysisResult | ecological_interactions | `Vec<EcologicalInteraction>` | **NONE FOUND** |
| BiologyAnalysisResult | habitat_features | `Vec<HabitatFeature>` | **NONE FOUND** |
| BiologyAnalysisResult | biodiversity_metrics | `Option<BiodiversityMetrics>` | main.rs:2776 |
| BiologyAnalysisResult | gene_regulatory_network | `Vec<RegulatoryEdge>` | **NONE FOUND** |
| BiologyAnalysisResult | protein_interaction_network | `Vec<ProteinInteraction>` | **NONE FOUND** |

### biology: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| pathway_interactions | FORMAT | KGML / SBML / BioPAX state these; those readers graph directly and do not fill this list |
| metabolites | FORMAT | KGML / SBML / BioPAX state these; those readers graph directly and do not fill this list |
| metabolic_reactions | FORMAT | KGML / SBML / BioPAX state these; those readers graph directly and do not fill this list |
| regulatory_elements | STATED | annotation of an experiment or study |
| cell_types | FORMAT | h5ad / 10x / spatial transcriptomics files (no native reader) |
| cell_clusters | FORMAT | h5ad / 10x / spatial transcriptomics files (no native reader) |
| cellular_processes | STATED | annotation of an experiment or study |
| cell_signaling_events | STATED | annotation of an experiment or study |
| organelles | STATED | annotation of an experiment or study |
| tissues | STATED | annotation of an experiment or study |
| tissue_compartments | STATED | annotation of an experiment or study |
| spatial_domains | FORMAT | h5ad / 10x / spatial transcriptomics files (no native reader) |
| histology_features | MODEL | histology image recognition |
| organs | STATED | annotation of an experiment or study |
| organ_systems | STATED | annotation of an experiment or study |
| physiological_states | STATED | annotation of an experiment or study |
| organism_phenotypes | STATED | annotation of an experiment or study |
| stated_correlations | STATED | annotation of an experiment or study |
| disease_associations | EXTERNAL | disease / drug databases |
| drug_targets | EXTERNAL | disease / drug databases |
| ecological_interactions | STATED | annotation of an experiment or study |
| habitat_features | STATED | annotation of an experiment or study |
| gene_regulatory_network | FORMAT | KGML / SBML / BioPAX state these; those readers graph directly and do not fill this list |
| protein_interaction_network | FORMAT | KGML / SBML / BioPAX state these; those readers graph directly and do not fill this list |

## chemistry — 7 of 15 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| ChemistryAnalysisResult | molecules | `Vec<MoleculeAnalysis>` | main.rs:1033 |
| ChemistryAnalysisResult | reactions | `Vec<ReactionAnalysis>` | main.rs:1033 |
| ChemistryAnalysisResult | pathways | `Vec<ChemicalPathway>` | **NONE FOUND** |
| MoleculeAnalysis | atoms | `Vec<Atom>` | main.rs:1372 |
| MoleculeAnalysis | bonds | `Vec<Bond>` | main.rs:1393 |
| MoleculeAnalysis | rings | `Vec<Ring>` | main.rs:1518 |
| MoleculeAnalysis | functional_groups | `Vec<FunctionalGroup>` | main.rs:1448 |
| MoleculeAnalysis | stereochemistry | `Option<Stereochemistry>` | **NONE FOUND** |
| MoleculeAnalysis | structure_3d | `Option<Structure3D>` | main.rs:1473 |
| MoleculeAnalysis | drug_likeness | `Option<DrugLikeness>` | **NONE FOUND** |
| MoleculeAnalysis | geometry | `Option<MoleculeGeometry>` | main.rs:1491 |
| ReactionAnalysis | mechanism | `Option<ReactionMechanism>` | **NONE FOUND** |
| ReactionAnalysis | thermodynamics | `Option<ReactionThermodynamics>` | **NONE FOUND** |
| ReactionAnalysis | kinetics | `Option<ReactionKinetics>` | **NONE FOUND** |
| ReactionAnalysis | reaction_centers | `Vec<usize>` | **NONE FOUND** |

### chemistry: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| pathways | FORMAT | reaction and pathway files (RXN / RDF, KGML) |
| stereochemistry | COMPUTE | from the molecular graph (CIP assignment, rule-based filters) |
| drug_likeness | COMPUTE | from the molecular graph (CIP assignment, rule-based filters) |
| mechanism | EXTERNAL | needs reference data or a quantum / kinetics engine |
| thermodynamics | EXTERNAL | needs reference data or a quantum / kinetics engine |
| kinetics | EXTERNAL | needs reference data or a quantum / kinetics engine |
| reaction_centers | FORMAT | reaction and pathway files (RXN / RDF, KGML) |

## code — 0 of 10 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| CodeAnalysisResult | functions | `Vec<FunctionDef>` | main.rs:980 |
| CodeAnalysisResult | classes | `Vec<ClassDef>` | main.rs:2676 |
| CodeAnalysisResult | imports | `Vec<ImportDef>` | main.rs:911 |
| CodeAnalysisResult | exports | `Vec<ExportDef>` | main.rs:2750 |
| CodeAnalysisResult | variables | `Vec<VariableDef>` | main.rs:2751 |
| CodeAnalysisResult | type_definitions | `Vec<TypeDef>` | main.rs:2752 |
| CodeAnalysisResult | comments | `Vec<Comment>` | main.rs:2753 |
| CodeAnalysisResult | function_calls | `Vec<FunctionCall>` | main.rs:2761 |
| CodeAnalysisResult | entry_points | `Vec<String>` | main.rs:2772 |
| CodeAnalysisResult | call_sequence | `Vec<CallSequenceEntry>` | main.rs:2772 |

## control — 5 of 16 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| StabilityAnalysis | poles | `Vec<Pole>` | main.rs:1759 |
| ControlStatedLinks | regulation_to_zero | `Vec<RegulationTarget>` | **NONE FOUND** |
| ControlStatedLinks | gain_schedules | `Vec<GainSchedule>` | **NONE FOUND** |
| ControlAnalysisResult | plants | `Vec<PlantModel>` | main.rs:2457 |
| ControlAnalysisResult | controllers | `Vec<Controller>` | only from an analysis action result, main.rs:2420 |
| ControlAnalysisResult | sensors | `Vec<Sensor>` | main.rs:3138 |
| ControlAnalysisResult | actuators | `Vec<Actuator>` | **NONE FOUND** |
| ControlAnalysisResult | feedback_loops | `Vec<FeedbackLoop>` | **NONE FOUND** |
| ControlAnalysisResult | identified_models | `Vec<IdentifiedModel>` | only from an analysis action result, main.rs:2426 |
| ControlAnalysisResult | stability_analyses | `Vec<StabilityAnalysis>` | main.rs:2454 |
| ControlAnalysisResult | frequency_responses | `Vec<FrequencyResponseData>` | only from an analysis action result, main.rs:2423 |
| ControlAnalysisResult | simulation_results | `Vec<SimulationResult>` | only from an analysis action result, main.rs:2424 |
| ControlAnalysisResult | verification_results | `Vec<VerificationResult>` | main.rs:3099 |
| ControlAnalysisResult | designed_controllers | `Vec<Controller>` | only from an analysis action result, main.rs:2421 |
| ControlAnalysisResult | mpc_problems | `Vec<MPCProblem>` | **NONE FOUND** |
| ControlAnalysisResult | lqr_solutions | `Vec<LQRSolution>` | only from an analysis action result, main.rs:2427 |

### control: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| regulation_to_zero | STATED | the system design states it |
| gain_schedules | COMPUTE | design methods over a stated plant; weights and operating points must be stated |
| actuators | STATED | the system design states it |
| feedback_loops | STATED | the system design states it |
| mpc_problems | COMPUTE | design methods over a stated plant; weights and operating points must be stated |

## depth — 12 of 17 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| DepthStatedLinks | surface_of | `Vec<DepthSurfaceOf>` | **NONE FOUND** |
| DepthStatedLinks | cluster_volumes | `Vec<DepthClusterVolume>` | main.rs:2064 |
| DepthStatedLinks | mesh_sources | `Vec<DepthMeshSource>` | **NONE FOUND** |
| DepthStatedLinks | registrations | `Vec<DepthRegistration>` | **NONE FOUND** |
| DepthStatedLinks | cluster_normals | `Vec<DepthClusterNormal>` | **NONE FOUND** |
| DepthAnalysisResult | depth_maps | `Vec<DepthMap>` | **NONE FOUND** |
| DepthAnalysisResult | point_clusters | `Vec<PointCluster>` | main.rs:2066 |
| DepthAnalysisResult | extracted_planes | `Vec<ExtractedPlane>` | only from an analysis action result, main.rs:1914 |
| DepthAnalysisResult | reconstructed_meshes | `Vec<ReconstructedMesh>` | only from an analysis action result, main.rs:1913 |
| DepthAnalysisResult | surface_patches | `Vec<SurfacePatch>` | **NONE FOUND** |
| DepthAnalysisResult | occlusion_regions | `Vec<OcclusionRegion>` | **NONE FOUND** |
| DepthAnalysisResult | change_detections | `Vec<ChangeRegion>` | **NONE FOUND** |
| DepthAnalysisResult | classified_objects | `Vec<ClassifiedObject>` | **NONE FOUND** |
| DepthAnalysisResult | scene_understanding | `Option<SceneUnderstanding>` | **NONE FOUND** |
| DepthAnalysisResult | sensor_type | `Option<DepthSensorType>` | main.rs:254 |
| DepthAnalysisResult | scan_positions | `Vec<ScanPosition>` | **NONE FOUND** |
| DepthAnalysisResult | classification_labels | `Vec<LiDARClassLabel>` | **NONE FOUND** |

### depth: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| surface_of | STATED | capture setup: which surface, mesh source, scan position, labels |
| mesh_sources | STATED | capture setup: which surface, mesh source, scan position, labels |
| registrations | COMPUTE | registration, normals, depth maps, patches, occlusion and change between stated clouds |
| cluster_normals | COMPUTE | registration, normals, depth maps, patches, occlusion and change between stated clouds |
| depth_maps | COMPUTE | registration, normals, depth maps, patches, occlusion and change between stated clouds |
| surface_patches | COMPUTE | registration, normals, depth maps, patches, occlusion and change between stated clouds |
| occlusion_regions | COMPUTE | registration, normals, depth maps, patches, occlusion and change between stated clouds |
| change_detections | COMPUTE | registration, normals, depth maps, patches, occlusion and change between stated clouds |
| classified_objects | MODEL | object and scene recognition |
| scene_understanding | MODEL | object and scene recognition |
| scan_positions | STATED | capture setup: which surface, mesh source, scan position, labels |
| classification_labels | STATED | capture setup: which surface, mesh source, scan position, labels |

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

### electromagnetic: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| obstructions | STATED | survey / link design: obstacles, pattern ownership, envelopes, modelled paths |
| pattern_of | STATED | survey / link design: obstacles, pattern ownership, envelopes, modelled paths |
| envelopes | STATED | survey / link design: obstacles, pattern ownership, envelopes, modelled paths |
| model_paths | STATED | survey / link design: obstacles, pattern ownership, envelopes, modelled paths |
| diffractions | STATED | survey / link design: obstacles, pattern ownership, envelopes, modelled paths |
| spectrum_snapshots | COMPUTE | from IQ samples (SigMF is read): spectra, occupancy, detection; thresholds stated |
| frequency_occupancy | COMPUTE | from IQ samples (SigMF is read): spectra, occupancy, detection; thresholds stated |
| detected_signals | COMPUTE | from IQ samples (SigMF is read): spectra, occupancy, detection; thresholds stated |
| unclassified_signals | COMPUTE | from IQ samples (SigMF is read): spectra, occupancy, detection; thresholds stated |
| emitters | MODEL | emitter and interference-source identification |
| doa_estimates | COMPUTE | from array geometry and synchronised captures, or from stated antennas and terrain |
| tdoa_localizations | COMPUTE | from array geometry and synchronised captures, or from stated antennas and terrain |
| propagation_paths | COMPUTE | from array geometry and synchronised captures, or from stated antennas and terrain |
| coverage_maps | COMPUTE | from array geometry and synchronised captures, or from stated antennas and terrain |
| propagation_models | COMPUTE | from array geometry and synchronised captures, or from stated antennas and terrain |
| antenna_patterns | FORMAT | antenna pattern files (MSI / NSMA) |
| interference_events | COMPUTE | from IQ samples (SigMF is read): spectra, occupancy, detection; thresholds stated |
| interference_sources | MODEL | emitter and interference-source identification |

## geospatial — 11 of 19 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| GeoStatedLinks | versions | `Vec<GeoVersionChange>` | **NONE FOUND** |
| GeoStatedLinks | terrain_sources | `Vec<GeoTerrainSource>` | **NONE FOUND** |
| GeoAnalysisResult | locations | `Vec<GeoLocation>` | geometry.rs:1444 |
| GeoAnalysisResult | regions | `Vec<GeoRegion>` | geometry.rs:1480 |
| GeoAnalysisResult | routes | `Vec<GeoRoute>` | geometry.rs:1460 |
| GeoAnalysisResult | boundaries | `Vec<GeoBoundary>` | **NONE FOUND** |
| GeoAnalysisResult | pois | `Vec<PointOfInterest>` | geometry.rs:1434 |
| GeoAnalysisResult | trajectories | `Vec<GeoTrajectory>` | **NONE FOUND** |
| GeoAnalysisResult | terrain_models | `Vec<TerrainModel>` | **NONE FOUND** |
| GeoAnalysisResult | elevation_profiles | `Vec<ElevationProfile>` | **NONE FOUND** |
| GeoAnalysisResult | raster_layers | `Vec<RasterLayer>` | only from an analysis action result, main.rs:2260 |
| GeoAnalysisResult | topology | `Option<GeoTopology>` | **NONE FOUND** |
| GeoAnalysisResult | connectivity_graph | `Vec<RoadNetworkEdge>` | **NONE FOUND** |
| GeoAnalysisResult | coverage_areas | `Vec<CoverageArea>` | only from an analysis action result, main.rs:2261 |
| GeoAnalysisResult | viewsheds | `Vec<Viewshed>` | **NONE FOUND** |
| GeoAnalysisResult | flood_zones | `Vec<FloodZone>` | **NONE FOUND** |
| GeoAnalysisResult | change_regions | `Vec<GeoChangeRegion>` | **NONE FOUND** |
| GeoAnalysisResult | geocoded_places | `Vec<GeocodedPlace>` | main.rs:2487 |
| GeoAnalysisResult | data_sources | `Vec<String>` | main.rs:2487 |

### geospatial: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| versions | FORMAT | GeoJSON / Shapefile / GPX / OSM history |
| terrain_sources | STATED | which source a terrain came from |
| boundaries | FORMAT | GeoJSON / Shapefile / GPX / OSM history |
| trajectories | FORMAT | GeoJSON / Shapefile / GPX / OSM history |
| terrain_models | COMPUTE | from the elevation grid (dem.rs) and vector layers; observer, level and tolerance stated |
| elevation_profiles | COMPUTE | from the elevation grid (dem.rs) and vector layers; observer, level and tolerance stated |
| topology | FORMAT | GeoJSON / Shapefile / GPX / OSM history |
| connectivity_graph | COMPUTE | from the elevation grid (dem.rs) and vector layers; observer, level and tolerance stated |
| viewsheds | COMPUTE | from the elevation grid (dem.rs) and vector layers; observer, level and tolerance stated |
| flood_zones | COMPUTE | from the elevation grid (dem.rs) and vector layers; observer, level and tolerance stated |
| change_regions | COMPUTE | from the elevation grid (dem.rs) and vector layers; observer, level and tolerance stated |

## haptic — 18 of 21 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| HapticStatedLinks | slides | `Vec<HapticSlideOn>` | **NONE FOUND** |
| HapticStatedLinks | deformations | `Vec<HapticDeformsUnder>` | **NONE FOUND** |
| HapticAnalysisResult | contact_events | `Vec<ContactEvent>` | **NONE FOUND** |
| HapticAnalysisResult | contact_sequence | `Vec<ContactPhase>` | **NONE FOUND** |
| HapticAnalysisResult | pressure_maps | `Vec<PressureMap>` | **NONE FOUND** |
| HapticAnalysisResult | ft_sequence | `Vec<FTSample>` | main.rs:1725 |
| HapticAnalysisResult | force_profiles | `Vec<ForceProfile>` | main.rs:1746 |
| HapticAnalysisResult | torque_profiles | `Vec<TorqueProfile>` | **NONE FOUND** |
| HapticAnalysisResult | shear_force_vectors | `Vec<ShearVector>` | **NONE FOUND** |
| HapticAnalysisResult | slip_events | `Vec<SlipEvent>` | main.rs:1498 |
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

### haptic: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| slides | STATED | the instrument or experiment records which surfaces, contacts and objects |
| deformations | COMPUTE | from force / pressure / vibration time series; sensor calibration and thresholds stated |
| contact_events | STATED | the instrument or experiment records which surfaces, contacts and objects |
| contact_sequence | COMPUTE | from force / pressure / vibration time series; sensor calibration and thresholds stated |
| pressure_maps | COMPUTE | from force / pressure / vibration time series; sensor calibration and thresholds stated |
| torque_profiles | COMPUTE | from force / pressure / vibration time series; sensor calibration and thresholds stated |
| shear_force_vectors | COMPUTE | from force / pressure / vibration time series; sensor calibration and thresholds stated |
| vibration_events | COMPUTE | from force / pressure / vibration time series; sensor calibration and thresholds stated |
| vibration_spectra | COMPUTE | from force / pressure / vibration time series; sensor calibration and thresholds stated |
| texture_descriptors | COMPUTE | from force / pressure / vibration time series; sensor calibration and thresholds stated |
| texture_classification | MODEL | texture / material / pose recognition |
| compliance_model | COMPUTE | from force / pressure / vibration time series; sensor calibration and thresholds stated |
| material_identification | MODEL | texture / material / pose recognition |
| deformation_maps | COMPUTE | from force / pressure / vibration time series; sensor calibration and thresholds stated |
| contact_geometry | COMPUTE | from force / pressure / vibration time series; sensor calibration and thresholds stated |
| grip_analysis | COMPUTE | from force / pressure / vibration time series; sensor calibration and thresholds stated |
| contact_points | STATED | the instrument or experiment records which surfaces, contacts and objects |
| object_pose_estimate | MODEL | texture / material / pose recognition |

## hyperspectral — 9 of 17 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| HyperspectralAnalysisResult | temporal_observations | `Vec<DatedObservation>` | **NONE FOUND** |
| HyperspectralAnalysisResult | wavelengths_nm | `Vec<f32>` | main.rs:1520 |
| HyperspectralAnalysisResult | spectral_signatures | `Vec<SpectralSignature>` | main.rs:1519 |
| HyperspectralAnalysisResult | endmembers | `Vec<Endmember>` | **NONE FOUND** |
| HyperspectralAnalysisResult | unmixed_maps | `Vec<UnmixedMap>` | main.rs:2374 |
| HyperspectralAnalysisResult | materials | `Vec<MaterialComponent>` | main.rs:1076 |
| HyperspectralAnalysisResult | material_map | `Option<MaterialMap>` | **NONE FOUND** |
| HyperspectralAnalysisResult | chemical_maps | `Vec<ChemicalMap>` | only from an analysis action result, main.rs:2225 |
| HyperspectralAnalysisResult | chemical_components | `Vec<ChemicalComponent>` | **NONE FOUND** |
| HyperspectralAnalysisResult | vegetation_indices | `Vec<SpectralIndexResult>` | only from an analysis action result, main.rs:2227 |
| HyperspectralAnalysisResult | vegetation_health | `Option<VegetationHealthMap>` | **NONE FOUND** |
| HyperspectralAnalysisResult | plant_stress_indicators | `Vec<PlantStressIndicator>` | **NONE FOUND** |
| HyperspectralAnalysisResult | anomaly_map | `Option<AnomalyMap>` | main.rs:2467 |
| HyperspectralAnalysisResult | anomaly_pixels | `Vec<AnomalyPixel>` | **NONE FOUND** |
| HyperspectralAnalysisResult | land_cover_map | `Option<LandCoverMap>` | only from an analysis action result, main.rs:2228 |
| HyperspectralAnalysisResult | classified_classes | `Vec<LandCoverClass>` | **NONE FOUND** |
| HyperspectralAnalysisResult | bad_band_mask | `Vec<u32>` | **NONE FOUND** |

### hyperspectral: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| temporal_observations | STATED | acquisition series and bad-band list (ENVI header `bbl` can state the latter) |
| endmembers | COMPUTE | from the cube: endmember extraction, anomaly scores; counts and thresholds stated |
| material_map | MODEL | classification against a library or trained model |
| chemical_components | MODEL | classification against a library or trained model |
| vegetation_health | MODEL | classification against a library or trained model |
| plant_stress_indicators | MODEL | classification against a library or trained model |
| anomaly_pixels | COMPUTE | from the cube: endmember extraction, anomaly scores; counts and thresholds stated |
| classified_classes | MODEL | classification against a library or trained model |
| bad_band_mask | STATED | acquisition series and bad-band list (ENVI header `bbl` can state the latter) |

## image — 7 of 8 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| ImageAnalysisResult | objects | `Vec<DetectedObject>` | **NONE FOUND** |
| ImageAnalysisResult | regions | `Vec<ImageRegion>` | **NONE FOUND** |
| ImageAnalysisResult | text_regions | `Vec<TextRegion>` | **NONE FOUND** |
| ImageAnalysisResult | faces | `Vec<DetectedFace>` | **NONE FOUND** |
| ImageAnalysisResult | dominant_colors | `Vec<Color>` | main.rs:1441 |
| CompositionAnalysis | focal_points | `Vec<FocalPoint>` | **NONE FOUND** |
| CompositionAnalysis | leading_lines | `Vec<LeadingLine>` | **NONE FOUND** |
| CompositionAnalysis | depth_layers | `Vec<DepthLayer>` | **NONE FOUND** |

### image: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| objects | MODEL | object, region, text and face recognition (or an OCR tool) |
| regions | MODEL | object, region, text and face recognition (or an OCR tool) |
| text_regions | MODEL | object, region, text and face recognition (or an OCR tool) |
| faces | MODEL | object, region, text and face recognition (or an OCR tool) |
| focal_points | COMPUTE | saliency, line detection, depth ordering |
| leading_lines | COMPUTE | saliency, line detection, depth ordering |
| depth_layers | COMPUTE | saliency, line detection, depth ordering |

## kinematics — 9 of 22 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| KinematicsAnalysisResult | kinematic_chains | `Vec<KinematicChain>` | main.rs:2350 |
| KinematicsAnalysisResult | joints | `Vec<Joint>` | bvh.rs:14 |
| KinematicsAnalysisResult | links | `Vec<Link>` | main.rs:1486 |
| KinematicsAnalysisResult | end_effectors | `Vec<EndEffector>` | **NONE FOUND** |
| KinematicsAnalysisResult | workspace_volumes | `Vec<WorkspaceVolume>` | only from an analysis action result, main.rs:2168 |
| KinematicsAnalysisResult | reachable_poses | `Vec<ReachablePose>` | **NONE FOUND** |
| KinematicsAnalysisResult | singularities | `Vec<SingularityPoint>` | **NONE FOUND** |
| KinematicsAnalysisResult | gait_cycles | `Vec<GaitCycle>` | main.rs:2420 |
| KinematicsAnalysisResult | gait_phases | `Vec<GaitPhase>` | main.rs:2421 |
| KinematicsAnalysisResult | step_events | `Vec<StepEvent>` | main.rs:2407 |
| KinematicsAnalysisResult | ground_reaction_forces | `Vec<GRFData>` | **NONE FOUND** |
| KinematicsAnalysisResult | body_segments | `Vec<BodySegment>` | main.rs:2460 |
| KinematicsAnalysisResult | muscle_groups | `Vec<MuscleGroup>` | main.rs:2475 |
| KinematicsAnalysisResult | joint_moments | `Vec<JointMoment>` | **NONE FOUND** |
| KinematicsAnalysisResult | center_of_mass_trajectory | `Vec<COMPoint>` | **NONE FOUND** |
| KinematicsAnalysisResult | mechanism_links | `Vec<MechanismLink>` | main.rs:1473 |
| KinematicsAnalysisResult | mechanism_joints | `Vec<MechanismJoint>` | main.rs:1474 |
| KinematicsAnalysisResult | transmission_ratios | `Vec<TransmissionRatio>` | **NONE FOUND** |
| KinematicsAnalysisResult | urdf_transmissions | `Vec<serde_json::Value>` | main.rs:2203 |
| KinematicsAnalysisResult | bio_mech_mappings | `Vec<BioMechMapping>` | **NONE FOUND** |
| KinematicsAnalysisResult | planned_trajectories | `Vec<PlannedTrajectory>` | only from an analysis action result, main.rs:2167 |
| KinematicsAnalysisResult | grf_sites | `Vec<GrfSite>` | **NONE FOUND** |

### kinematics: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| end_effectors | FORMAT | URDF / MJCF / SDF / OSIM state end links, transmissions and mappings |
| reachable_poses | COMPUTE | from the chain, joint ranges and recorded motion / force data |
| singularities | COMPUTE | from the chain, joint ranges and recorded motion / force data |
| ground_reaction_forces | COMPUTE | from the chain, joint ranges and recorded motion / force data |
| joint_moments | COMPUTE | from the chain, joint ranges and recorded motion / force data |
| center_of_mass_trajectory | COMPUTE | from the chain, joint ranges and recorded motion / force data |
| transmission_ratios | FORMAT | URDF / MJCF / SDF / OSIM state end links, transmissions and mappings |
| bio_mech_mappings | FORMAT | URDF / MJCF / SDF / OSIM state end links, transmissions and mappings |
| grf_sites | STATED | force-plate placement |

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
| MathAnalysisResult | parse_result | `Option<ParseResult>` | main.rs:1497 |
| MathAnalysisResult | proof_analysis | `Option<ProofAnalysis>` | **NONE FOUND** |

### math: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| steps | COMPUTE | extend the native parser over stated proof text (steps, named uses, scope, dependencies) |
| axioms_used | COMPUTE | extend the native parser over stated proof text (steps, named uses, scope, dependencies) |
| theorems_used | COMPUTE | extend the native parser over stated proof text (steps, named uses, scope, dependencies) |
| definitions_used | COMPUTE | extend the native parser over stated proof text (steps, named uses, scope, dependencies) |
| gaps | MODEL | finding a gap in a proof is a judgement |
| scope_tree | COMPUTE | extend the native parser over stated proof text (steps, named uses, scope, dependencies) |
| dependencies | COMPUTE | extend the native parser over stated proof text (steps, named uses, scope, dependencies) |
| content_keywords | COMPUTE | extend the native parser over stated proof text (steps, named uses, scope, dependencies) |
| proof_analysis | COMPUTE | extend the native parser over stated proof text (steps, named uses, scope, dependencies) |

## network — 14 of 24 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| NetworkAnalysisResult | hosts | `Vec<NetworkHost>` | main.rs:2077 |
| NetworkAnalysisResult | subnets | `Vec<Subnet>` | **NONE FOUND** |
| NetworkAnalysisResult | routers | `Vec<Router>` | **NONE FOUND** |
| NetworkAnalysisResult | switches | `Vec<Switch>` | **NONE FOUND** |
| NetworkAnalysisResult | firewalls | `Vec<FirewallDevice>` | **NONE FOUND** |
| NetworkAnalysisResult | load_balancers | `Vec<LoadBalancer>` | **NONE FOUND** |
| NetworkAnalysisResult | wireless_aps | `Vec<WirelessAP>` | **NONE FOUND** |
| NetworkAnalysisResult | services | `Vec<NetworkService>` | **NONE FOUND** |
| NetworkAnalysisResult | service_dependencies | `Vec<ServiceDependency>` | **NONE FOUND** |
| NetworkAnalysisResult | flow_paths | `Vec<FlowPath>` | main.rs:2112 |
| NetworkAnalysisResult | top_talkers | `Vec<TopTalker>` | main.rs:2127 |
| NetworkAnalysisResult | protocol_distribution | `Vec<ProtocolStat>` | main.rs:2127 |
| NetworkAnalysisResult | routing_entries | `Vec<RoutingEntry>` | main.rs:2135 |
| NetworkAnalysisResult | encapsulations | `Vec<Encapsulation>` | main.rs:2129 |
| NetworkAnalysisResult | as_paths | `Vec<ASPath>` | main.rs:2136 |
| NetworkAnalysisResult | bgp_peers | `Vec<BGPPeer>` | **NONE FOUND** |
| NetworkAnalysisResult | vlans | `Vec<VLAN>` | **NONE FOUND** |
| NetworkAnalysisResult | security_zones | `Vec<SecurityZone>` | **NONE FOUND** |
| NetworkAnalysisResult | network_segments | `Vec<NetworkSegment>` | only from an analysis action result, main.rs:2426 |
| NetworkAnalysisResult | resilience_metrics | `Option<ResilienceMetrics>` | main.rs:2631 |
| NetworkAnalysisResult | anomalies | `Vec<NetworkAnomaly>` | main.rs:2691 |
| NetworkAnalysisResult | cloud_vpcs | `Vec<CloudVPC>` | **NONE FOUND** |
| NetworkAnalysisResult | overlay_networks | `Vec<OverlayNetwork>` | **NONE FOUND** |
| NetworkAnalysisResult | kubernetes_services | `Vec<K8sService>` | **NONE FOUND** |

### network: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| subnets | FORMAT | device configurations and dumps; extend netconf.rs |
| routers | FORMAT | device configurations and dumps; extend netconf.rs |
| switches | FORMAT | device configurations and dumps; extend netconf.rs |
| firewalls | FORMAT | device configurations and dumps; extend netconf.rs |
| load_balancers | FORMAT | device configurations and dumps; extend netconf.rs |
| wireless_aps | FORMAT | device configurations and dumps; extend netconf.rs |
| services | FORMAT | cloud / cluster / service manifests (Terraform state, Kubernetes YAML) |
| service_dependencies | FORMAT | cloud / cluster / service manifests (Terraform state, Kubernetes YAML) |
| bgp_peers | FORMAT | device configurations and dumps; extend netconf.rs |
| vlans | FORMAT | device configurations and dumps; extend netconf.rs |
| security_zones | FORMAT | device configurations and dumps; extend netconf.rs |
| cloud_vpcs | FORMAT | cloud / cluster / service manifests (Terraform state, Kubernetes YAML) |
| overlay_networks | FORMAT | cloud / cluster / service manifests (Terraform state, Kubernetes YAML) |
| kubernetes_services | FORMAT | cloud / cluster / service manifests (Terraform state, Kubernetes YAML) |

## proteomics — 13 of 30 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| ProteomicsAnalysisResult | proteins | `Vec<Protein>` | main.rs:1634 |
| ProteomicsAnalysisResult | protein_isoforms | `Vec<ProteinIsoform>` | **NONE FOUND** |
| ProteomicsAnalysisResult | structures | `Vec<ProteinStructure>` | main.rs:2553 |
| ProteomicsAnalysisResult | domains | `Vec<ProteinDomain>` | main.rs:1639 |
| ProteomicsAnalysisResult | active_sites | `Vec<ActiveSite>` | main.rs:1641 |
| ProteomicsAnalysisResult | binding_sites | `Vec<BindingSite>` | main.rs:1642 |
| ProteomicsAnalysisResult | structural_motifs | `Vec<StructuralMotif>` | main.rs:1640 |
| ProteomicsAnalysisResult | secondary_structure_regions | `Vec<SecondaryStructureRegion>` | main.rs:2557 |
| ProteomicsAnalysisResult | ptms | `Vec<PostTranslationalModification>` | main.rs:1654 |
| ProteomicsAnalysisResult | glycosylation_sites | `Vec<GlycosylationSite>` | main.rs:1648 |
| ProteomicsAnalysisResult | ubiquitination_sites | `Vec<UbiquitinationSite>` | **NONE FOUND** |
| ProteomicsAnalysisResult | cleavage_sites | `Vec<CleavageSite>` | **NONE FOUND** |
| ProteomicsAnalysisResult | disulfide_bonds | `Vec<DisulfideBond>` | main.rs:1643 |
| ProteomicsAnalysisResult | signal_peptides | `Vec<SignalPeptide>` | main.rs:1644 |
| ProteomicsAnalysisResult | protein_protein_interactions | `Vec<ProteinProteinInteraction>` | **NONE FOUND** |
| ProteomicsAnalysisResult | protein_dna_interactions | `Vec<ProteinDNAInteraction>` | **NONE FOUND** |
| ProteomicsAnalysisResult | protein_ligand_interactions | `Vec<ProteinLigandInteraction>` | only from an analysis action result, main.rs:2482 |
| ProteomicsAnalysisResult | complexes | `Vec<ProteinComplex>` | **NONE FOUND** |
| ProteomicsAnalysisResult | expression_data | `Vec<ProteinExpression>` | main.rs:1679 |
| ProteomicsAnalysisResult | differential_expression | `Vec<DifferentialExpression>` | **NONE FOUND** |
| ProteomicsAnalysisResult | go_terms | `Vec<GOTermAnnotation>` | main.rs:1662 |
| ProteomicsAnalysisResult | pathway_memberships | `Vec<PathwayMembership>` | only from an analysis action result, main.rs:2483 |
| ProteomicsAnalysisResult | enzyme_activities | `Vec<EnzymeActivity>` | **NONE FOUND** |
| ProteomicsAnalysisResult | subcellular_locations | `Vec<SubcellularLocation>` | main.rs:1666 |
| ProteomicsAnalysisResult | sequence_alignments | `Vec<SequenceAlignment>` | only from an analysis action result, main.rs:2484 |
| ProteomicsAnalysisResult | orthologs | `Vec<OrthologRelation>` | **NONE FOUND** |
| ProteomicsAnalysisResult | paralog_clusters | `Vec<ParalogCluster>` | **NONE FOUND** |
| ProteomicsAnalysisResult | ms_identifications | `Vec<MSIdentification>` | **NONE FOUND** |
| ProteomicsAnalysisResult | ms_quantifications | `Vec<MSQuantification>` | **NONE FOUND** |
| ProteomicsAnalysisResult | peptide_evidence | `Vec<PeptideEvidence>` | **NONE FOUND** |

### proteomics: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| protein_isoforms | FORMAT | UniProt features, PDB / mmCIF, mzIdentML / MaxQuant tables, OrthoXML |
| ubiquitination_sites | FORMAT | UniProt features, PDB / mmCIF, mzIdentML / MaxQuant tables, OrthoXML |
| cleavage_sites | FORMAT | UniProt features, PDB / mmCIF, mzIdentML / MaxQuant tables, OrthoXML |
| protein_protein_interactions | EXTERNAL | interaction databases |
| protein_dna_interactions | EXTERNAL | interaction databases |
| complexes | FORMAT | UniProt features, PDB / mmCIF, mzIdentML / MaxQuant tables, OrthoXML |
| differential_expression | COMPUTE | statistics over stated replicates / kinetic series |
| enzyme_activities | COMPUTE | statistics over stated replicates / kinetic series |
| orthologs | FORMAT | UniProt features, PDB / mmCIF, mzIdentML / MaxQuant tables, OrthoXML |
| paralog_clusters | FORMAT | UniProt features, PDB / mmCIF, mzIdentML / MaxQuant tables, OrthoXML |
| ms_identifications | FORMAT | UniProt features, PDB / mmCIF, mzIdentML / MaxQuant tables, OrthoXML |
| ms_quantifications | FORMAT | UniProt features, PDB / mmCIF, mzIdentML / MaxQuant tables, OrthoXML |
| peptide_evidence | FORMAT | UniProt features, PDB / mmCIF, mzIdentML / MaxQuant tables, OrthoXML |

## radar — 13 of 18 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| RadarStatedLinks | detections | `Vec<RadarDetectionLink>` | **NONE FOUND** |
| RadarStatedLinks | lineage | `Vec<RadarLineage>` | **NONE FOUND** |
| RadarStatedLinks | images_of | `Vec<RadarImageOf>` | **NONE FOUND** |
| RadarAnalysisResult | operating_mode | `Option<RadarOperatingMode>` | **NONE FOUND** |
| RadarAnalysisResult | polarizations | `Vec<Polarization>` | **NONE FOUND** |
| RadarAnalysisResult | range_doppler_map | `Option<RangeDopplerMap>` | **NONE FOUND** |
| RadarAnalysisResult | sar_images | `Vec<SARImageResult>` | only from an analysis action result, main.rs:2489 |
| RadarAnalysisResult | pulse_compressed_profiles | `Vec<RangeProfile>` | main.rs:3183 |
| RadarAnalysisResult | targets | `Vec<RadarTarget>` | main.rs:2808 |
| RadarAnalysisResult | target_tracks | `Vec<TargetTrack>` | only from an analysis action result, main.rs:2490 |
| RadarAnalysisResult | clutter_regions | `Vec<ClutterRegion>` | **NONE FOUND** |
| RadarAnalysisResult | weather_patterns | `Vec<WeatherPattern>` | main.rs:2726 |
| RadarAnalysisResult | precipitation_cells | `Vec<PrecipitationCell>` | **NONE FOUND** |
| RadarAnalysisResult | material_signatures | `Vec<RadarMaterialSignature>` | **NONE FOUND** |
| RadarAnalysisResult | polarimetric_decompositions | `Vec<PolarimetricDecomposition>` | **NONE FOUND** |
| RadarAnalysisResult | velocity_vectors | `Vec<VelocityVector>` | **NONE FOUND** |
| RadarAnalysisResult | point_cloud_3d | `Vec<RadarPoint3D>` | **NONE FOUND** |
| RadarAnalysisResult | platform_data | `Option<PlatformData>` | **NONE FOUND** |

### radar: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| detections | COMPUTE | from I/Q data whose layout is stated; thresholds stated |
| lineage | STATED | platform log and collection facts |
| images_of | STATED | platform log and collection facts |
| operating_mode | STATED | platform log and collection facts |
| polarizations | STATED | platform log and collection facts |
| range_doppler_map | COMPUTE | from I/Q data whose layout is stated; thresholds stated |
| clutter_regions | COMPUTE | from I/Q data whose layout is stated; thresholds stated |
| precipitation_cells | MODEL | weather and material classification |
| material_signatures | MODEL | weather and material classification |
| polarimetric_decompositions | COMPUTE | from I/Q data whose layout is stated; thresholds stated |
| velocity_vectors | COMPUTE | from I/Q data whose layout is stated; thresholds stated |
| point_cloud_3d | COMPUTE | from I/Q data whose layout is stated; thresholds stated |
| platform_data | STATED | platform log and collection facts |

## sonar — 17 of 21 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| SonarStatedLinks | echo_detections | `Vec<SonarEchoLink>` | **NONE FOUND** |
| SonarStatedLinks | velocities | `Vec<SonarVelocity>` | **NONE FOUND** |
| SonarStatedLinks | beamforming | `Vec<SonarBeamforming>` | **NONE FOUND** |
| SonarStatedLinks | shadows | `Vec<SonarShadow>` | **NONE FOUND** |
| SonarStatedLinks | ray_paths | `Vec<SonarRayPath>` | **NONE FOUND** |
| SonarStatedLinks | scatterers | `Vec<SonarScatterer>` | **NONE FOUND** |
| SonarAnalysisResult | sound_speed_profile | `Vec<(f32, f32)>` | **NONE FOUND** |
| SonarAnalysisResult | sonar_type | `Option<SonarType>` | main.rs:217 |
| SonarAnalysisResult | echo_returns | `Vec<SonarEcho>` | **NONE FOUND** |
| SonarAnalysisResult | targets | `Vec<SonarTarget>` | **NONE FOUND** |
| SonarAnalysisResult | clutter_echoes | `Vec<ClutterEcho>` | **NONE FOUND** |
| SonarAnalysisResult | bathymetry | `Option<BathymetryData>` | main.rs:2113 |
| SonarAnalysisResult | acoustic_signatures | `Vec<AcousticSignature>` | only from an analysis action result, main.rs:1953 |
| SonarAnalysisResult | sub_bottom_layers | `Vec<SubBottomLayer>` | **NONE FOUND** |
| SonarAnalysisResult | subsurface_features | `Vec<SubsurfaceFeature>` | **NONE FOUND** |
| SonarAnalysisResult | biological_detections | `Vec<BiologicalDetection>` | **NONE FOUND** |
| SonarAnalysisResult | fish_school_detections | `Vec<FishSchool>` | **NONE FOUND** |
| SonarAnalysisResult | current_vectors | `Vec<AcousticCurrentVector>` | **NONE FOUND** |
| SonarAnalysisResult | acoustic_point_cloud | `Vec<AcousticPoint3D>` | **NONE FOUND** |
| SonarAnalysisResult | propagation_model | `Option<PropagationModel>` | main.rs:2168 |
| SonarAnalysisResult | platform_data | `Option<SonarPlatformData>` | **NONE FOUND** |

### sonar: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| echo_detections | COMPUTE | echo detection, Doppler, shadows, ray tracing over stated samples and geometry |
| velocities | COMPUTE | echo detection, Doppler, shadows, ray tracing over stated samples and geometry |
| beamforming | FORMAT | survey formats XTF / JSF / S7K / GSF (no native reader) |
| shadows | COMPUTE | echo detection, Doppler, shadows, ray tracing over stated samples and geometry |
| ray_paths | COMPUTE | echo detection, Doppler, shadows, ray tracing over stated samples and geometry |
| scatterers | COMPUTE | echo detection, Doppler, shadows, ray tracing over stated samples and geometry |
| sound_speed_profile | STATED | survey log, sound-speed cast, platform data |
| echo_returns | FORMAT | survey formats XTF / JSF / S7K / GSF (no native reader) |
| targets | MODEL | target, fish-school and biological recognition |
| clutter_echoes | MODEL | target, fish-school and biological recognition |
| sub_bottom_layers | FORMAT | survey formats XTF / JSF / S7K / GSF (no native reader) |
| subsurface_features | MODEL | target, fish-school and biological recognition |
| biological_detections | MODEL | target, fish-school and biological recognition |
| fish_school_detections | MODEL | target, fish-school and biological recognition |
| current_vectors | COMPUTE | echo detection, Doppler, shadows, ray tracing over stated samples and geometry |
| acoustic_point_cloud | FORMAT | survey formats XTF / JSF / S7K / GSF (no native reader) |
| platform_data | STATED | survey log, sound-speed cast, platform data |

## sound — 8 of 16 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| SoundAnalysisResult | sound_events | `Vec<SoundEvent>` | main.rs:2290 |
| SoundAnalysisResult | background_events | `Vec<BackgroundSoundEvent>` | **NONE FOUND** |
| SoundAnalysisResult | vocalizations | `Vec<Vocalization>` | **NONE FOUND** |
| SoundAnalysisResult | vocalization_units | `Vec<VocalizationUnit>` | only from an analysis action result, main.rs:2210 |
| SoundAnalysisResult | species_detections | `Vec<SpeciesDetection>` | only from an analysis action result, main.rs:2209 |
| SoundAnalysisResult | individual_identifications | `Vec<IndividualID>` | **NONE FOUND** |
| SoundAnalysisResult | acoustic_signatures | `Vec<AcousticSignature>` | only from an analysis action result, main.rs:2212 |
| SoundAnalysisResult | echolocation_pulses | `Vec<EcholocationPulse>` | only from an analysis action result, main.rs:2213 |
| SoundAnalysisResult | echolocation_sequences | `Vec<EcholocationSequence>` | **NONE FOUND** |
| SoundAnalysisResult | source_localizations | `Vec<SourceLocalization>` | **NONE FOUND** |
| SoundAnalysisResult | propagation_paths | `Vec<AcousticPropagationPath>` | **NONE FOUND** |
| SoundAnalysisResult | acoustic_scene | `Option<AcousticScene>` | only from an analysis action result, main.rs:2211 |
| SoundAnalysisResult | ambient_noise_profile | `Option<AmbientNoiseProfile>` | **NONE FOUND** |
| SoundAnalysisResult | soundscape_indices | `Vec<SoundscapeIndex>` | **NONE FOUND** |
| SoundAnalysisResult | recording | `Option<RawWaveform>` | main.rs:2290 |
| SoundAnalysisResult | modulations | `Vec<EventModulation>` | main.rs:2279 |

### sound: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| background_events | MODEL | source, vocalisation and individual recognition |
| vocalizations | MODEL | source, vocalisation and individual recognition |
| individual_identifications | MODEL | source, vocalisation and individual recognition |
| echolocation_sequences | COMPUTE | from samples and stated microphone geometry: sequences, localisation, noise profile, indices |
| source_localizations | COMPUTE | from samples and stated microphone geometry: sequences, localisation, noise profile, indices |
| propagation_paths | COMPUTE | from samples and stated microphone geometry: sequences, localisation, noise profile, indices |
| ambient_noise_profile | COMPUTE | from samples and stated microphone geometry: sequences, localisation, noise profile, indices |
| soundscape_indices | COMPUTE | from samples and stated microphone geometry: sequences, localisation, noise profile, indices |

## text — 0 of 6 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| TextAnalysisResult | entities | `Vec<Entity>` | main.rs:4829 |
| TextAnalysisResult | topics | `Vec<Topic>` | main.rs:96 |
| TextAnalysisResult | keywords | `Vec<Keyword>` | main.rs:95 |
| TextAnalysisResult | sentiment | `Option<Sentiment>` | main.rs:5379 |
| SentenceAnalysis | relationships | `Vec<ChunkGrammarRelationship>` | main.rs:449 |
| SentenceAnalysis | sentiment | `Option<SentimentInfo>` | main.rs:5379 |

## thermal — 15 of 19 list fields have no producer found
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
| ThermalAnalysisResult | emissivity_map | `Option<EmissivityMap>` | main.rs:1965 |
| ThermalAnalysisResult | land_surface_temp | `Option<LandSurfaceTemp>` | **NONE FOUND** |
| ThermalAnalysisResult | anomalies | `Vec<ThermalAnomaly>` | main.rs:1178 |
| ThermalAnalysisResult | temporal_frames | `Vec<ThermalFrameSummary>` | **NONE FOUND** |
| ThermalAnalysisResult | temporal_trends | `Vec<TemporalTrend>` | only from an analysis action result, main.rs:1866 |
| ThermalAnalysisResult | heat_flux_map | `Option<HeatFluxMap>` | main.rs:2073 |
| ThermalAnalysisResult | heat_sources | `Vec<HeatSource>` | **NONE FOUND** |
| ThermalAnalysisResult | biological_signatures | `Vec<BiologicalThermalSignature>` | **NONE FOUND** |

### thermal: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| bridges | STATED | building / scene facts and sensor information |
| flux_through | STATED | building / scene facts and sensor information |
| adjacent_cold | STATED | building / scene facts and sensor information |
| geo_extent | STATED | building / scene facts and sensor information |
| sensor_info | STATED | building / scene facts and sensor information |
| temperature_histogram | COMPUTE | from radiometric frames whose units are stated |
| hotspots | COMPUTE | from radiometric frames whose units are stated |
| coldspots | COMPUTE | from radiometric frames whose units are stated |
| thermal_gradients | COMPUTE | from radiometric frames whose units are stated |
| isothermal_contours | COMPUTE | from radiometric frames whose units are stated |
| material_zones | MODEL | material, heat-source and living-body recognition |
| land_surface_temp | COMPUTE | from radiometric frames whose units are stated |
| temporal_frames | COMPUTE | from radiometric frames whose units are stated |
| heat_sources | MODEL | material, heat-source and living-body recognition |
| biological_signatures | MODEL | material, heat-source and living-body recognition |

## video — 3 of 8 list fields have no producer found
| structure | field | type | filled at |
|---|---|---|---|
| VideoAnalysisResult | scenes | `Vec<Scene>` | main.rs:808 |
| VideoAnalysisResult | shots | `Vec<Shot>` | **NONE FOUND** |
| VideoAnalysisResult | keyframes | `Vec<Keyframe>` | main.rs:1351 |
| VideoAnalysisResult | object_tracks | `Vec<ObjectTrack>` | main.rs:808 |
| VideoAnalysisResult | audio_analysis | `Option<AudioAnalysis>` | main.rs:1151 |
| AudioAnalysis | speech_segments | `Vec<AudioSegment>` | **NONE FOUND** |
| AudioAnalysis | music_segments | `Vec<AudioSegment>` | **NONE FOUND** |
| AudioAnalysis | silence_segments | `Vec<AudioSegment>` | main.rs:1373 |

### video: what each unfilled list needs
| field | kind | how to close it |
|---|---|---|
| shots | COMPUTE | shot boundaries and tracks over decoded frames |
| speech_segments | COMPUTE | run the audio pipeline over the video's sound track and carry its segments |
| music_segments | COMPUTE | run the audio pipeline over the video's sound track and carry its segments |

## Lists no graph builder reads
A value supplied in one of these is accepted and NOT drawn; the whole supplied analysis is kept in `zsei_data/supplied_analyses/` (host calls only). Closing each one means adding nodes / edges for it in that crate's `CreateGraph` (a text scan: a list read by destructuring would be named here wrongly).

| modality | count | lists |
|---|---|---|
| 3D | 21 | compositor_trees curves custom_attributes dynamic_paint_surfaces geometry_node_trees grease_pencil_layers hair_systems id_properties libraries metaballs motion_tracks physics_caches render_layers render_settings scenes solved_cameras spatial_relationships speakers surfaces tracking_markers volumes |
| BCI | 4 | electrode_labels impedances_kohm session_date subject_id |
| CAD | 4 | author cad_system creation_date drawing_annotations |
| audio | 8 | audio_events beats downbeats energy_curve genre instruments melody valence_curve |
| biology | 6 | histology_features metabolic_reactions pathway_interactions protein_interaction_network regulatory_elements spatial_domains |
| chemistry | 12 | drug_likeness inchi inchi_key iupac_name kinetics mechanism reaction_centers rings stereochemistry structure_3d structure_3d_absent_reason thermodynamics |
| code | 2 | call_sequence entry_points |
| control | 2 | designed_controllers lyapunov_function |
| depth | 3 | classification_labels scene_understanding sensor_type |
| electromagnetic | 18 | antenna_patterns coverage_maps detected_signals diffractions doa_estimates emitters envelopes frequency_occupancy interference_events interference_sources model_paths obstructions pattern_of propagation_models propagation_paths spectrum_snapshots tdoa_localizations unclassified_signals |
| geospatial | 6 | acquisition_date boundaries connectivity_graph data_sources raster_layers topology |
| haptic | 18 | compliance_model contact_events contact_geometry contact_points contact_sequence deformation_maps deformations force_profiles ft_sequence grip_analysis material_identification object_pose_estimate pressure_maps shear_force_vectors slides slip_events texture_descriptors torque_profiles |
| hyperspectral | 4 | acquisition_date bad_band_mask chemical_maps classified_classes |
| image | 3 | depth_layers focal_points leading_lines |
| kinematics | 3 | center_of_mass_trajectory joint_moments reachable_poses |
| math | 5 | dependencies gaps scope_tree steps title |
| network | 4 | as_paths network_segments overlay_networks wireless_aps |
| proteomics | 8 | cleavage_sites glycosylation_sites ms_quantifications peptide_evidence protein_dna_interactions protein_isoforms sequence_alignments ubiquitination_sites |
| radar | 4 | operating_mode polarimetric_decompositions polarizations precipitation_cells |
| sonar | 2 | sonar_type subsurface_features |
| sound | 1 | background_events |
| text | 2 | sentiment |
| thermal | 4 | acquisition_time geo_extent sensor_info temperature_histogram |
| video | 3 | music_segments silence_segments speech_segments |
