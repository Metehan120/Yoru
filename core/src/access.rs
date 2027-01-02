//! What you tell a screen reader, see `Ui::access`.
//!
//! Yoru cannot know what you build out of frames, so nothing is told by itself, also not by
//! widgets. Put nodes in the tree with `Ui::access`, and name those at its top with
//! `Ui::access_root`. All of it is only there with the `accessibility` feature.

use std::borrow::Cow;

use crate::NodeId;

/// What a node is. Any string is a role of your own, which is read out as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Role {
    #[default]
    Group,
    /// Text to read, given as the label.
    Label,
    Heading,
    Link,
    Image,
    Button,
    CheckBox,
    Switch,
    RadioGroup,
    RadioButton,
    Slider,
    ProgressBar,
    TextInput,
    ComboBox,
    List,
    ListItem,
    Tree,
    TreeItem,
    Menu,
    MenuItem,
    Tab,
    Dialog,
    /// Read out when it changes.
    Status,
    Custom(Cow<'static, str>),
}

impl From<&'static str> for Role {
    fn from(role: &'static str) -> Self {
        Self::Custom(role.into())
    }
}

impl From<String> for Role {
    fn from(role: String) -> Self {
        Self::Custom(role.into())
    }
}

/// What a node is set to.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Number(f64),
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<f32> for Value {
    fn from(value: f32) -> Self {
        Self::Number(value.into())
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<i32> for Value {
    fn from(value: i32) -> Self {
        Self::Number(value.into())
    }
}

/// A node of the tree a screen reader is told.
///
/// ```
/// # use yoru_core::access::{Access, Role};
/// let volume = Access::new(Role::Slider)
///     .label("Volume")
///     .value(0.6)
///     .range(0.0, 1.0);
/// let wheel = Access::new("color wheel").value("orange");
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Access {
    pub role: Role,
    pub label: Option<String>,
    pub description: Option<String>,
    pub value: Option<Value>,
    /// The lowest and the highest number.
    pub range: Option<(f64, f64)>,
    pub checked: Option<bool>,
    pub selected: Option<bool>,
    pub expanded: Option<bool>,
    /// In the order they are read. One that is hidden, removed or has no `Access` is left out.
    pub children: Vec<NodeId>,
}

impl Access {
    pub fn new(role: impl Into<Role>) -> Self {
        Self {
            role: role.into(),
            ..Self::default()
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn value(mut self, value: impl Into<Value>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn range(mut self, low: impl Into<f64>, high: impl Into<f64>) -> Self {
        self.range = Some((low.into(), high.into()));
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    pub fn children<I: Into<NodeId>>(mut self, children: impl IntoIterator<Item = I>) -> Self {
        self.children = children.into_iter().map(Into::into).collect();
        self
    }
}
