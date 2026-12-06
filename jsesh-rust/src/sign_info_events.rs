//! Change events for the sign-information editor model.

/// A change to the model's available tag categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TagEvent;

/// Changes emitted by a sign-information editor model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInfoModelEvent {
    Tag(TagEvent),
}

impl SignInfoModelEvent {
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
pub trait SignInfoModelEventListener {
    fn sign_info_model_changed(&mut self, event: &SignInfoModelEvent);
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let event = SignInfoModelEvent::Tag(TagEvent);
        let mut visitor = RecordingVisitor::default();

        event.accept(&mut visitor);

        assert_eq!(visitor.tag_events, 1);
    }

    #[test]
    fn adapter_ignores_tag_events() {
        SignInfoModelEvent::Tag(TagEvent).accept(&mut SignInfoModelEventAdapter);
    }
}
