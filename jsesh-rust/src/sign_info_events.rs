//! Change events for the sign-information editor model.

use std::sync::Arc;

/// Stable identity token used as the source of a sign-information event.
#[derive(Debug, Default)]
pub struct SignInfoModelEventSource;

/// A change to the model's available tag categories.
#[derive(Debug, Clone)]
pub struct TagEvent {
    source: Arc<SignInfoModelEventSource>,
}

impl TagEvent {
    pub fn new(source: Arc<SignInfoModelEventSource>) -> Self {
        Self { source }
    }

    pub fn source(&self) -> &Arc<SignInfoModelEventSource> {
        &self.source
    }
}

/// Changes emitted by a sign-information editor model.
#[derive(Debug, Clone)]
pub enum SignInfoModelEvent {
    Tag(TagEvent),
}

impl SignInfoModelEvent {
    /// The identity token of the model that emitted this event.
    pub fn source(&self) -> &Arc<SignInfoModelEventSource> {
        match self {
            Self::Tag(event) => event.source(),
        }
    }

    /// Dispatch this event to a visitor.
    pub fn accept(&self, visitor: &mut impl SignInfoModelEventVisitor) {
        match self {
            Self::Tag(event) => visitor.visit_tag_event(event),
        }
    }
}

/// Visitor for sign-information model events.
pub trait SignInfoModelEventVisitor {
    fn visit_tag_event(&mut self, event: &TagEvent);
}

/// No-op visitor, useful when only some event kinds need handling.
#[derive(Debug, Default)]
pub struct SignInfoModelEventAdapter;

impl SignInfoModelEventVisitor for SignInfoModelEventAdapter {
    fn visit_tag_event(&mut self, _event: &TagEvent) {}
}

/// Receives changes from a sign-information editor model.
pub trait SignInfoModelEventListener: Send + Sync {
    fn sign_info_model_changed(&self, event: &SignInfoModelEvent);
}

impl<F> SignInfoModelEventListener for F
where
    F: Fn(&SignInfoModelEvent) + Send + Sync,
{
    fn sign_info_model_changed(&self, event: &SignInfoModelEvent) {
        self(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[derive(Default)]
    struct RecordingVisitor {
        tag_events: usize,
    }

    impl SignInfoModelEventVisitor for RecordingVisitor {
        fn visit_tag_event(&mut self, _event: &TagEvent) {
            self.tag_events += 1;
        }
    }

    #[test]
    fn tag_events_dispatch_to_the_visitor() {
        let source = Arc::new(SignInfoModelEventSource);
        let event = SignInfoModelEvent::Tag(TagEvent::new(source.clone()));
        let mut visitor = RecordingVisitor::default();

        event.accept(&mut visitor);

        assert_eq!(visitor.tag_events, 1);
        assert!(Arc::ptr_eq(event.source(), &source));
    }

    #[test]
    fn adapter_ignores_tag_events() {
        let source = Arc::new(SignInfoModelEventSource);
        SignInfoModelEvent::Tag(TagEvent::new(source)).accept(&mut SignInfoModelEventAdapter);
    }
}
