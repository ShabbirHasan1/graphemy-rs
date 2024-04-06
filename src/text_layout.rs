use crate::character;
use crate::save::FileSettings;
use resvg::usvg;

pub fn typeset(
    input: Vec<character::Character>,
    size: f32,
    settings: &FileSettings,
) -> Result<usvg::Tree, Vec<character::BoundingBoxResolveError>> {
    let root = usvg::Node::new(usvg::NodeKind::Group(usvg::Group::default()));

    let mut tf = usvg::Transform::identity();
    let mut bbox = character::BoundingBox::default();

    let context = character::CharContext::default();

    for mut char in input {
        let bb = char.get_bb()?;
        bbox = bbox.max(&bb.transform(&tf));
        let char_node = char.draw(&tf, settings);
        root.append(char_node);
        let next = char.next(&context);
        tf = tf.post_translate(next.0, next.1);
    }

    let bb_with_margin = bbox.expand(5.0);
    let bb_size = bb_with_margin.size();
    let scale = (size / bb_size.0).min(size / bb_size.1);

    Ok(usvg::Tree {
        size: usvg::Size::from_wh(
            bb_with_margin.size().0 * scale,
            bb_with_margin.size().1 * scale,
        )
        .unwrap(),
        view_box: usvg::ViewBox {
            rect: usvg::NonZeroRect::from_ltrb(
                bb_with_margin.left,
                bb_with_margin.top,
                bb_with_margin.right,
                bb_with_margin.bottom,
            )
            .unwrap(),
            aspect: usvg::AspectRatio::default(),
        },
        root,
    })
}
