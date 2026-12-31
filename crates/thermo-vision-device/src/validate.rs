//! Rules that the form of the document cannot express.

use std::collections::BTreeMap;

use crate::{
    AMBIENT, AMBIENT_RANGE, Camera, Coupling, Distribution, Film, LinkBody, Manifest, Material,
    Mechanics, NodeBody, Problem, Quantity, Shape, SourceKind, Thermal, Violation, WeightedNode,
};

/// Largest accepted deviation of a direction or quaternion from length 1: numbers typed with seven
/// digits pass, a wrong component does not.
const UNIT_TOLERANCE: f64 = 1e-6;

/// Ten times more than soft rubber. A larger number is most likely in ppm/K.
const LARGEST_EXPANSION: f64 = 1e-2;

/// Limits of the magnitude of any number. They exclude nothing real, and products of a few numbers
/// between them neither overflow nor vanish.
const SMALLEST: f64 = 1e-30;
const LARGEST: f64 = 1e30;

type Rule = (fn(f64) -> bool, &'static str);

const POSITIVE: Rule = (
    |x| (SMALLEST..=LARGEST).contains(&x),
    "it must be positive, from 1e-30 to 1e30",
);
const FRACTION: Rule = (|x| (0.0..=1.0).contains(&x), "it must lie between 0 and 1");
const FINITE: Rule = (
    |x| x.abs() <= LARGEST,
    "it must be finite, at most 1e30 in magnitude",
);
const TEMPERATURE: Rule = (
    |x| AMBIENT_RANGE.contains(&x),
    "an ambient temperature is in kelvin, from 100 to 1000",
);
const EXPANSION: Rule = (
    |x| x.abs() <= LARGEST_EXPANSION,
    "an expansion coefficient is in 1/K and at most 0.01",
);

const SLOPE: Rule = (
    |x| x.abs() <= LARGEST_EXPANSION,
    "a relative change per kelvin is in 1/K and at most 0.01",
);

const FOCAL_LENGTH: Rule = (
    |x| (1e-4..=2.0).contains(&x),
    "a focal length is in metres, from 1e-4 to 2",
);

const PUPIL_MAGNIFICATION: Rule = (
    |x| (0.01..=1e4).contains(&x),
    "a pupil magnification lies between 0.01 and 10000",
);

const PUPIL_PLACE: Rule = (
    |x| x.abs() <= 2.0,
    "the place of the entrance pupil is in metres, at most 2 from the origin",
);

const F_NUMBER: Rule = (
    |x| (0.1..=1e3).contains(&x),
    "an f-number lies between 0.1 and 1000",
);

const PIXEL_PITCH: Rule = (
    |x| (1e-7..=1e-3).contains(&x),
    "a pixel pitch is in metres, from 1e-7 to 1e-3",
);

const MODULUS: Rule = (
    |x| (1e3..=1e13).contains(&x),
    "an elastic modulus is in pascal, from 1e3 to 1e13",
);

/// Every broken rule of `manifest`. What connects several elements is examined only if each is valid.
pub(crate) fn validate(manifest: &Manifest) -> Vec<Violation> {
    let mut checker = Checker {
        violations: Vec::new(),
    };
    checker.elements(manifest);
    if checker.violations.is_empty() {
        checker.regions(manifest);
        if let Some(mechanics) = &manifest.mechanics {
            checker.stacks(manifest, mechanics);
        }
        checker.thermal_graph(&manifest.thermal);
        if let Some(mechanics) = &manifest.mechanics {
            checker.mechanical_graph(mechanics);
        }
    }
    checker.violations
}

/// The ids of one list with the positions of their elements.
struct Index<'a> {
    kind: &'static str,
    positions: BTreeMap<&'a str, usize>,
}

/// An element: its place in the document and its id.
#[derive(Clone, Copy)]
struct At<'a> {
    path: &'a str,
    id: &'a str,
}

struct Checker {
    violations: Vec<Violation>,
}

impl Checker {
    fn report(&mut self, path: String, id: Option<&str>, problem: Problem) {
        self.violations.push(Violation {
            path,
            id: id.map(str::to_owned),
            problem,
        });
    }

    fn report_at(&mut self, at: At<'_>, field: &str, problem: Problem) {
        self.report(join(at.path, field), Some(at.id), problem);
    }

    /// Checks the ids of a list and indexes them.
    fn index<'a>(
        &mut self,
        list: &str,
        kind: &'static str,
        ids: impl Iterator<Item = &'a str>,
    ) -> Index<'a> {
        let mut positions = BTreeMap::new();
        for (position, id) in ids.enumerate() {
            let path = format!("{list}[{position}]");
            let is_valid = !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
            if !is_valid {
                self.report(path.clone(), Some(id), Problem::InvalidId);
            }
            if id == AMBIENT && matches!(kind, "node" | "source") {
                self.report(path.clone(), Some(id), Problem::ReservedId);
            }
            if let Some(first) = positions.get(id) {
                let first = format!("{list}[{first}]");
                self.report(path, Some(id), Problem::DuplicateId { first });
            } else {
                positions.insert(id, position);
            }
        }
        Index { kind, positions }
    }

    /// The position of `id` in `index`. A missing one is reported.
    fn resolve(&mut self, at: At<'_>, field: &str, index: &Index<'_>, id: &str) -> Option<usize> {
        let position = index.positions.get(id).copied();
        if position.is_none() {
            let problem = Problem::UnknownReference {
                kind: index.kind,
                id: id.to_owned(),
            };
            self.report_at(at, field, problem);
        }
        position
    }

    fn number(&mut self, at: At<'_>, field: &str, value: f64, (holds, rule): Rule) {
        if !value.is_finite() || !holds(value) {
            self.report_at(at, field, Problem::NonPhysical { value, rule });
        }
    }

    /// Checks a quantity. The rule must hold in its whole range.
    fn quantity(&mut self, at: At<'_>, field: &str, quantity: &Quantity, rule: Rule) {
        let [low, high] = quantity.range;
        let numbers = [
            ("value", quantity.value),
            ("range[0]", low),
            ("range[1]", high),
        ];
        let before = self.violations.len();
        for (name, value) in numbers {
            self.number(at, &join(field, name), value, rule);
        }
        if self.violations.len() == before {
            let range = join(field, "range");
            if !(low <= quantity.value && quantity.value <= high) {
                let rule = "the value must lie inside its range, given as [low, high]";
                self.report_at(at, &range, Problem::BadRange { rule });
            } else if quantity.distribution == Distribution::Lognormal && low <= 0.0 {
                let rule = "a lognormal quantity needs a positive range";
                self.report_at(at, &range, Problem::BadRange { rule });
            }
        }
        if quantity.source.kind != SourceKind::Assumed
            && quantity.source.reference.trim().is_empty()
        {
            self.report_at(at, &join(field, "source"), Problem::MissingSource);
        }
        if let Some([low, high]) = quantity.valid {
            // The comparison is false for NaN.
            if !(low > 0.0 && low < high && high.is_finite()) {
                let rule = "the valid temperatures are [low, high] in kelvin, both positive";
                self.report_at(at, &join(field, "valid"), Problem::BadRange { rule });
            }
        }
    }

    fn unit(&mut self, at: At<'_>, field: &str, components: &[f64]) {
        let norm = components.iter().map(|x| x * x).sum::<f64>().sqrt();
        // Written so that NaN fails.
        let is_unit = (norm - 1.0).abs() <= UNIT_TOLERANCE;
        if !is_unit {
            self.report_at(at, field, Problem::NotUnit { norm });
        }
    }

    fn different_ends(&mut self, at: At<'_>, a: &str, b: &str) {
        if a == b {
            self.report_at(at, "", Problem::SameEnds { end: a.to_owned() });
        }
    }

    fn not_empty<T>(&mut self, path: &str, id: Option<&str>, list: &[T]) {
        if list.is_empty() {
            self.report(path.to_owned(), id, Problem::Empty);
        }
    }

    fn elements(&mut self, manifest: &Manifest) {
        let materials = self.index("materials", "material", ids(&manifest.materials, |m| &m.id));
        let parts = self.index("parts", "part", ids(&manifest.parts, |p| &p.id));
        for (i, material) in manifest.materials.iter().enumerate() {
            let path = format!("materials[{i}]");
            let at = At {
                path: &path,
                id: &material.id,
            };
            for (field, property, rule) in [
                ("density", &material.density, POSITIVE),
                ("specific_heat", &material.specific_heat, POSITIVE),
                ("conductivity", &material.conductivity, POSITIVE),
                ("expansion", &material.expansion, EXPANSION),
                ("elastic_modulus", &material.elastic_modulus, MODULUS),
            ] {
                if let Some(quantity) = property {
                    self.quantity(at, field, quantity, rule);
                }
            }
        }
        for (i, part) in manifest.parts.iter().enumerate() {
            let path = format!("parts[{i}]");
            let at = At {
                path: &path,
                id: &part.id,
            };
            self.resolve(at, "material", &materials, &part.material);
            self.shape(at, &part.shape);
        }

        // The material of a part, if both exist.
        let material_of = |part: &str| -> Option<&Material> {
            let part = &manifest.parts[*parts.positions.get(part)?];
            let position = *materials.positions.get(part.material.as_str())?;
            Some(&manifest.materials[position])
        };
        let nodes = self.index(
            "thermal.nodes",
            "node",
            ids(&manifest.thermal.nodes, |n| &n.id),
        );
        self.thermal(&manifest.thermal, &parts, &nodes, material_of);
        let frames = manifest.mechanics.as_ref().map_or_else(
            || Index {
                kind: "frame",
                positions: BTreeMap::new(),
            },
            |mechanics| {
                let frames = self.mechanics(mechanics, &parts, &nodes, material_of);
                self.layers(mechanics, &materials, &manifest.materials, &nodes);
                frames
            },
        );
        self.index("cameras", "camera", ids(&manifest.cameras, |c| &c.id));
        for (i, camera) in manifest.cameras.iter().enumerate() {
            let path = format!("cameras[{i}]");
            let at = At {
                path: &path,
                id: &camera.id,
            };
            self.camera(at, camera, &frames, &nodes);
            if let Some(position) =
                self.resolve(at, "sensor.material", &materials, &camera.sensor.material)
                && manifest.materials[position].expansion.is_none()
            {
                let material = &manifest.materials[position];
                self.missing(at, "sensor.material", material, "expansion");
            }
            // The entrance pupil keeps its distance from the origin of the frame up to the expansion of the part.
            let carrier = manifest
                .mechanics
                .iter()
                .flat_map(|mechanics| &mechanics.frames)
                .find(|frame| frame.id == camera.lens.frame)
                .and_then(|frame| material_of(&frame.part));
            if let Some(material) = carrier
                && material.expansion.is_none()
            {
                self.missing(at, "lens.frame", material, "expansion");
            }
        }
    }

    /// Checks a camera, except for the materials that it needs.
    fn camera(&mut self, at: At<'_>, camera: &Camera, frames: &Index<'_>, nodes: &Index<'_>) {
        let before = self.violations.len();
        let Camera { sensor, lens, .. } = camera;
        self.resolve(at, "sensor.frame", frames, &sensor.frame);
        self.mean(at, "sensor.mean", nodes, &sensor.mean);
        self.number(at, "sensor.pixel_pitch", sensor.pixel_pitch, PIXEL_PITCH);
        for (axis, size) in sensor.image_size.into_iter().enumerate() {
            let field = format!("sensor.image_size[{axis}]");
            self.number(at, &field, f64::from(size), POSITIVE);
        }
        for (axis, value) in sensor.principal_point.into_iter().enumerate() {
            let field = format!("sensor.principal_point[{axis}]");
            self.number(at, &field, value, FINITE);
        }

        self.resolve(at, "lens.frame", frames, &lens.frame);
        if sensor.frame == lens.frame {
            let frame = lens.frame.clone();
            self.report_at(at, "", Problem::SameFrame { frame });
        }
        self.mean(at, "lens.mean", nodes, &lens.mean);
        self.number(at, "lens.f_number", lens.f_number, F_NUMBER);
        for (field, quantity, rule) in [
            ("focal_length", &lens.focal_length, FOCAL_LENGTH),
            ("focus_distance", &lens.focus_distance, POSITIVE),
            (
                "pupil_magnification",
                &lens.pupil_magnification,
                PUPIL_MAGNIFICATION,
            ),
            ("entrance_pupil", &lens.entrance_pupil, PUPIL_PLACE),
            ("focal_length_slope", &lens.focal_length_slope, SLOPE),
            ("principal_point_slope", &lens.principal_point_slope, SLOPE),
            (
                "pupil_magnification_slope",
                &lens.pupil_magnification_slope,
                SLOPE,
            ),
        ] {
            self.quantity(at, &join("lens", field), quantity, rule);
        }
        // The front focal point lies `f / m_p` in front of the entrance pupil. Only what is farther away has a real image.
        let value = lens.focus_distance.range[0];
        let nearest = lens.focal_length.range[1] / lens.pupil_magnification.range[0];
        if self.violations.len() == before && value <= nearest {
            let rule = "it must exceed focal length / pupil magnification, also at the ends of the ranges, or nothing \
                        is sharp on the sensor";
            let problem = Problem::NonPhysical { value, rule };
            self.report_at(at, "lens.focus_distance.range[0]", problem);
        }
    }

    fn shape(&mut self, at: At<'_>, shape: &Shape) {
        match *shape {
            Shape::Box { size } => {
                for (axis, edge) in size.into_iter().enumerate() {
                    self.number(at, &format!("shape.size[{axis}]"), edge, POSITIVE);
                }
            }
            Shape::Irregular {
                volume,
                length,
                thickness,
            } => {
                let before = self.violations.len();
                self.number(at, "shape.volume", volume, POSITIVE);
                self.number(at, "shape.length", length, POSITIVE);
                self.number(at, "shape.thickness", thickness, POSITIVE);
                if self.violations.len() > before {
                    return;
                }
                if thickness > length {
                    let rule = "it cannot exceed the longest dimension";
                    let value = thickness;
                    self.report_at(at, "shape.thickness", Problem::NonPhysical { value, rule });
                }
                if volume > length.powi(3) {
                    let rule = "it cannot exceed a cube of the longest dimension; it is in m³";
                    let value = volume;
                    self.report_at(at, "shape.volume", Problem::NonPhysical { value, rule });
                }
            }
        }
    }

    /// The region of a node must have room for its share of the part. This finds a length that is too short,
    /// for example because it belongs to a finer division. One that is too long only causes a warning later.
    fn regions(&mut self, manifest: &Manifest) {
        let nodes = &manifest.thermal.nodes;
        let mut totals: BTreeMap<&str, f64> = BTreeMap::new();
        for node in nodes {
            if let NodeBody::Part { part, weight, .. } = &node.body {
                *totals.entry(part).or_default() += weight;
            }
        }
        let volumes: BTreeMap<&str, f64> = manifest
            .parts
            .iter()
            .map(|part| (part.id.as_str(), part.shape.volume()))
            .collect();
        for (i, node) in nodes.iter().enumerate() {
            let NodeBody::Part {
                part,
                weight,
                length,
            } = &node.body
            else {
                continue;
            };
            let volume = volumes[part.as_str()] * weight / totals[part.as_str()];
            // The margin of 10 % is for lengths that were rounded.
            if volume > 1.1 * length.powi(3) {
                let path = format!("thermal.nodes[{i}].body.length");
                let rule = "a cube of this size is smaller than the node's share of the part";
                let value = *length;
                self.report(path, Some(&node.id), Problem::NonPhysical { value, rule });
            }
        }
    }

    fn thermal<'m>(
        &mut self,
        thermal: &Thermal,
        parts: &Index<'_>,
        nodes: &Index<'_>,
        material_of: impl Fn(&str) -> Option<&'m Material>,
    ) {
        let temperature = &thermal.ambient.reference_temperature;
        let at = At {
            path: "thermal",
            id: AMBIENT,
        };
        self.quantity(
            at,
            "ambient.reference_temperature",
            temperature,
            TEMPERATURE,
        );

        self.not_empty("thermal.nodes", None, &thermal.nodes);
        for (i, node) in thermal.nodes.iter().enumerate() {
            let path = format!("thermal.nodes[{i}]");
            let at = At {
                path: &path,
                id: &node.id,
            };
            match &node.body {
                NodeBody::Part {
                    part,
                    weight,
                    length,
                } => {
                    self.resolve(at, "body.part", parts, part);
                    self.number(at, "body.weight", *weight, POSITIVE);
                    self.number(at, "body.length", *length, POSITIVE);
                }
                NodeBody::Lump { capacity } => {
                    if let Some(capacity) = capacity {
                        self.quantity(at, "body.capacity", capacity, POSITIVE);
                    }
                }
            }
        }

        self.index(
            "thermal.couplings",
            "coupling",
            thermal.couplings.iter().map(Coupling::id),
        );
        for (i, coupling) in thermal.couplings.iter().enumerate() {
            let path = format!("thermal.couplings[{i}]");
            let at = At {
                path: &path,
                id: coupling.id(),
            };
            if let Coupling::Surface { node, .. } = coupling {
                self.resolve(at, "node", nodes, node);
            } else {
                let (a, b) = coupling.ends();
                for (field, end) in [("a", a), ("b", b)] {
                    if end != AMBIENT {
                        self.resolve(at, field, nodes, end);
                    }
                }
                self.different_ends(at, a, b);
            }
            match coupling {
                Coupling::Conduction {
                    part, length, area, ..
                } => {
                    self.number(at, "length", *length, POSITIVE);
                    self.number(at, "area", *area, POSITIVE);
                    self.resolve(at, "part", parts, part);
                    if let Some(material) = material_of(part)
                        && material.conductivity.is_none()
                    {
                        self.missing(at, "part", material, "conductivity");
                    }
                }
                Coupling::Contact {
                    coefficient, area, ..
                } => {
                    self.quantity(at, "coefficient", coefficient, POSITIVE);
                    self.number(at, "area", *area, POSITIVE);
                }
                Coupling::Conductance { conductance, .. } => {
                    self.quantity(at, "conductance", conductance, POSITIVE);
                }
                Coupling::Surface {
                    area,
                    film,
                    emissivity,
                    ..
                } => {
                    self.number(at, "area", *area, POSITIVE);
                    match film {
                        Film::Given { coefficient } => {
                            self.quantity(at, "film.coefficient", coefficient, POSITIVE);
                        }
                        Film::Natural { height, factor } => {
                            self.number(at, "film.height", *height, POSITIVE);
                            self.quantity(at, "film.factor", factor, POSITIVE);
                        }
                    }
                    self.quantity(at, "emissivity", emissivity, FRACTION);
                }
            }
        }

        self.index(
            "thermal.sources",
            "source",
            ids(&thermal.sources, |s| &s.id),
        );
        for (i, source) in thermal.sources.iter().enumerate() {
            let path = format!("thermal.sources[{i}]");
            let at = At {
                path: &path,
                id: &source.id,
            };
            self.resolve(at, "node", nodes, &source.node);
            self.quantity(at, "reference_power", &source.reference_power, FINITE);
        }
    }

    fn missing(&mut self, at: At<'_>, field: &str, material: &Material, property: &'static str) {
        let material = material.id.clone();
        self.report_at(at, field, Problem::MissingProperty { material, property });
    }

    /// Checks the mechanical elements and returns the index of the frames.
    fn mechanics<'a, 'm>(
        &mut self,
        mechanics: &'a Mechanics,
        parts: &Index<'_>,
        nodes: &Index<'_>,
        material_of: impl Fn(&str) -> Option<&'m Material>,
    ) -> Index<'a> {
        let frames = self.index(
            "mechanics.frames",
            "frame",
            ids(&mechanics.frames, |f| &f.id),
        );
        for (i, frame) in mechanics.frames.iter().enumerate() {
            let path = format!("mechanics.frames[{i}]");
            let at = At {
                path: &path,
                id: &frame.id,
            };
            self.resolve(at, "part", parts, &frame.part);
        }
        if !frames.positions.contains_key(mechanics.base.as_str()) {
            let id = mechanics.base.clone();
            let problem = Problem::UnknownReference { kind: "frame", id };
            self.report("mechanics.base".to_owned(), None, problem);
        }

        self.index("mechanics.links", "link", ids(&mechanics.links, |l| &l.id));
        for (i, link) in mechanics.links.iter().enumerate() {
            let path = format!("mechanics.links[{i}]");
            let at = At {
                path: &path,
                id: &link.id,
            };
            let ends = self.frame_parts(at, &frames, mechanics, &link.a, &link.b);
            if let Some((a, b)) = ends {
                if a != b {
                    let (a, b) = (a.to_owned(), b.to_owned());
                    self.report_at(at, "", Problem::LinkBetweenParts { a, b });
                } else if matches!(link.body, LinkBody::Solid { .. })
                    && let Some(material) = material_of(a)
                    && material.expansion.is_none()
                {
                    self.missing(at, "", material, "expansion");
                }
            }
            self.unit(at, "a_se3_b.rotation", &link.a_se3_b.rotation);
            for (axis, value) in link.a_se3_b.translation.into_iter().enumerate() {
                let field = format!("a_se3_b.translation[{axis}]");
                self.number(at, &field, value, FINITE);
            }
            let LinkBody::Solid { mean, gradient } = &link.body else {
                continue;
            };
            self.mean(at, "body.mean", nodes, mean);
            if let Some(gradient) = gradient {
                self.resolve(at, "body.gradient.low", nodes, &gradient.low);
                self.resolve(at, "body.gradient.high", nodes, &gradient.high);
                if gradient.low == gradient.high {
                    let end = gradient.low.clone();
                    self.report_at(at, "body.gradient", Problem::SameEnds { end });
                }
                self.number(at, "body.gradient.distance", gradient.distance, POSITIVE);
                self.number(at, "body.gradient.middle", gradient.middle, FINITE);
                self.unit(at, "body.gradient.direction", &gradient.direction);
            }
        }

        self.index(
            "mechanics.joints",
            "joint",
            ids(&mechanics.joints, |j| &j.id),
        );
        for (i, joint) in mechanics.joints.iter().enumerate() {
            let path = format!("mechanics.joints[{i}]");
            let at = At {
                path: &path,
                id: &joint.id,
            };
            if let Some((a, b)) = self.frame_parts(at, &frames, mechanics, &joint.a, &joint.b)
                && a == b
            {
                let part = a.to_owned();
                self.report_at(at, "", Problem::JointInsidePart { part });
            }
        }
        frames
    }

    fn mean(&mut self, at: At<'_>, field: &str, nodes: &Index<'_>, mean: &[WeightedNode]) {
        self.not_empty(&join(at.path, field), Some(at.id), mean);
        for (k, entry) in mean.iter().enumerate() {
            let field = format!("{field}[{k}]");
            self.resolve(at, &join(&field, "node"), nodes, &entry.node);
            self.number(at, &join(&field, "weight"), entry.weight, POSITIVE);
        }
    }

    /// Checks the bodies of the bonded links.
    fn layers(
        &mut self,
        mechanics: &Mechanics,
        materials: &Index<'_>,
        material_list: &[Material],
        nodes: &Index<'_>,
    ) {
        for (i, link) in mechanics.links.iter().enumerate() {
            let LinkBody::Bonded {
                low,
                high,
                direction,
                interface,
            } = &link.body
            else {
                continue;
            };
            let path = format!("mechanics.links[{i}]");
            let at = At {
                path: &path,
                id: &link.id,
            };
            for (name, layer) in [("low", low), ("high", high)] {
                let field = |name_of_field: &str| format!("body.{name}.{name_of_field}");
                let material = field("material");
                if let Some(position) = self.resolve(at, &material, materials, &layer.material) {
                    let entry = &material_list[position];
                    if entry.expansion.is_none() {
                        self.missing(at, &material, entry, "expansion");
                    }
                    if entry.elastic_modulus.is_none() {
                        self.missing(at, &material, entry, "elastic modulus");
                    }
                }
                self.number(at, &field("thickness"), layer.thickness, POSITIVE);
                self.mean(at, &field("mean"), nodes, &layer.mean);
            }
            self.unit(at, "body.direction", direction);
            self.number(at, "body.interface", *interface, FINITE);
        }
    }

    /// Bonded layers must fit into their part, and both frames of the link must lie in the layers. This finds
    /// numbers in millimetres and an interface with the wrong sign.
    fn stacks(&mut self, manifest: &Manifest, mechanics: &Mechanics) {
        let lengths: BTreeMap<&str, f64> = manifest
            .parts
            .iter()
            .map(|part| (part.id.as_str(), part.shape.length()))
            .collect();
        let part_lengths: BTreeMap<&str, f64> = mechanics
            .frames
            .iter()
            .map(|frame| (frame.id.as_str(), lengths[frame.part.as_str()]))
            .collect();
        for (i, link) in mechanics.links.iter().enumerate() {
            let LinkBody::Bonded {
                low,
                high,
                direction,
                interface,
            } = &link.body
            else {
                continue;
            };
            let path = format!("mechanics.links[{i}]");
            let at = At {
                path: &path,
                id: &link.id,
            };
            let thickness = low.thickness + high.thickness;
            // Room for rounded numbers.
            let margin = 0.01 * thickness;
            if thickness > part_lengths[link.a.as_str()] + margin {
                let rule =
                    "the layers together cannot be thicker than the longest dimension of the part";
                let value = thickness;
                self.report_at(at, "body", Problem::NonPhysical { value, rule });
                continue;
            }
            let way = link.a_se3_b.translation.iter().zip(direction);
            let height: f64 = way.map(|(t, n)| t * n).sum();
            let inside = |z: f64| (-low.thickness - margin..=high.thickness + margin).contains(&z);
            if !(inside(-interface) && inside(height - interface)) {
                let rule = "both frames of the link must lie in the layers";
                let value = *interface;
                self.report_at(at, "body.interface", Problem::NonPhysical { value, rule });
            }
        }
    }

    /// The parts that carry frames `a` and `b`, if these are two existing frames.
    fn frame_parts<'a>(
        &mut self,
        at: At<'_>,
        frames: &Index<'_>,
        mechanics: &'a Mechanics,
        a: &str,
        b: &str,
    ) -> Option<(&'a str, &'a str)> {
        let first = self.resolve(at, "a", frames, a);
        let second = self.resolve(at, "b", frames, b);
        self.different_ends(at, a, b);
        let part = |position: usize| mechanics.frames[position].part.as_str();
        (a != b).then_some((part(first?), part(second?)))
    }

    /// Every node needs a path to the surroundings.
    fn thermal_graph(&mut self, thermal: &Thermal) {
        let mut graph = Graph::new(thermal.nodes.iter().map(|n| n.id.as_str()).chain([AMBIENT]));
        for (i, coupling) in thermal.couplings.iter().enumerate() {
            let (a, b) = coupling.ends();
            graph.connect(a, b, i);
        }
        let reached = graph.reached_from(AMBIENT);
        for (i, node) in thermal.nodes.iter().enumerate() {
            if !reached.contains_key(node.id.as_str()) {
                let path = format!("thermal.nodes[{i}]");
                self.report(path, Some(&node.id), Problem::FloatingNode);
            }
        }
    }

    /// Links and closed joints must form one tree, and the frames of each part must hang together by
    /// links alone. Without the second rule, a part held at two frames without a link between them would
    /// look like two separate branches.
    fn mechanical_graph(&mut self, mechanics: &Mechanics) {
        let frame_ids = || mechanics.frames.iter().map(|f| f.id.as_str());
        let part_of: BTreeMap<&str, &str> = mechanics
            .frames
            .iter()
            .map(|f| (f.id.as_str(), f.part.as_str()))
            .collect();

        let mut inside_parts = Graph::new(frame_ids());
        for (i, link) in mechanics.links.iter().enumerate() {
            inside_parts.connect(&link.a, &link.b, i);
        }
        let mut first_of_part: BTreeMap<&str, &str> = BTreeMap::new();
        for (i, frame) in mechanics.frames.iter().enumerate() {
            let first = *first_of_part.entry(&frame.part).or_insert(&frame.id);
            if !inside_parts
                .reached_from(first)
                .contains_key(frame.id.as_str())
            {
                let problem = Problem::UnlinkedFrame {
                    part: frame.part.clone(),
                    other: first.to_owned(),
                };
                self.report(format!("mechanics.frames[{i}]"), Some(&frame.id), problem);
            }
        }

        // An edge below `links.len()` is a link, the others are joints.
        let links = mechanics.links.iter().map(|l| (&l.a, &l.b, true));
        let joints = mechanics.joints.iter().map(|j| (&j.a, &j.b, !j.released));
        let mut tree = Graph::new(frame_ids());
        for (edge, (a, b, holds)) in links.chain(joints).enumerate() {
            if !holds {
                continue;
            }
            let Some(way) = tree.way(a, b) else {
                tree.connect(a, b, edge);
                continue;
            };
            let mut ring = way;
            ring.push((a, edge));
            let mut parts: Vec<String> = Vec::new();
            let mut ring_links = Vec::new();
            let mut ring_joints = Vec::new();
            for (frame, edge) in ring {
                let part = part_of[frame];
                if !parts.iter().any(|known| known == part) {
                    parts.push(part.to_owned());
                }
                match edge.checked_sub(mechanics.links.len()) {
                    None => ring_links.push(mechanics.links[edge].id.clone()),
                    Some(joint) => ring_joints.push(mechanics.joints[joint].id.clone()),
                }
            }
            let problem = Problem::ClosedLoop {
                parts,
                links: ring_links,
                joints: ring_joints,
            };
            self.report("mechanics".to_owned(), None, problem);
        }

        let reached = tree.reached_from(&mechanics.base);
        for (i, frame) in mechanics.frames.iter().enumerate() {
            if !reached.contains_key(frame.id.as_str()) {
                let base = mechanics.base.clone();
                self.report(
                    format!("mechanics.frames[{i}]"),
                    Some(&frame.id),
                    Problem::DetachedFrame { base },
                );
            }
        }
    }
}

fn ids<'a, T>(list: &'a [T], id: impl Fn(&'a T) -> &'a String) -> impl Iterator<Item = &'a str> {
    list.iter().map(move |element| id(element).as_str())
}

fn join(path: &str, field: &str) -> String {
    if field.is_empty() {
        path.to_owned()
    } else {
        format!("{path}.{field}")
    }
}

/// An undirected graph of named vertices. Edges carry a number that the caller chooses.
struct Graph<'a> {
    neighbours: BTreeMap<&'a str, Vec<(&'a str, usize)>>,
}

impl<'a> Graph<'a> {
    fn new(vertices: impl Iterator<Item = &'a str>) -> Self {
        Self {
            neighbours: vertices.map(|vertex| (vertex, Vec::new())).collect(),
        }
    }

    fn connect(&mut self, a: &'a str, b: &'a str, edge: usize) {
        self.neighbours.entry(a).or_default().push((b, edge));
        self.neighbours.entry(b).or_default().push((a, edge));
    }

    /// Every vertex reached from `start`, with the vertex and the edge through which it was reached. The
    /// start itself has none.
    fn reached_from(&self, start: &'a str) -> BTreeMap<&'a str, Option<(&'a str, usize)>> {
        let mut reached = BTreeMap::from([(start, None)]);
        let mut pending = vec![start];
        while let Some(vertex) = pending.pop() {
            for &(next, edge) in self.neighbours.get(vertex).into_iter().flatten() {
                reached.entry(next).or_insert_with(|| {
                    pending.push(next);
                    Some((vertex, edge))
                });
            }
        }
        reached
    }

    /// The way from `a` to `b`: from `b` backwards, each vertex with the edge that leads on to `a`.
    /// Empty if they are the same, `None` if there is no way.
    fn way(&self, a: &'a str, b: &'a str) -> Option<Vec<(&'a str, usize)>> {
        let reached = self.reached_from(a);
        let mut way = Vec::new();
        let mut vertex = b;
        while let Some((previous, edge)) = *reached.get(vertex)? {
            way.push((vertex, edge));
            vertex = previous;
        }
        Some(way)
    }
}
