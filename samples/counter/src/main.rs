use appcore::prelude::*;

struct Counter {
    count: State<u32>,
    add: ButtonInteractionState,
}

impl App for Counter {
    type Body = VStack;

    fn new() -> Self {
        Self {
            count: State::new(0),
            add: ButtonInteractionState::new(),
        }
    }

    fn window(&self) -> WindowOptions {
        WindowOptions::new("Counter").compact()
    }

    fn body(&self, _context: &ViewContext) -> Self::Body {
        let count = self.count.clone();
        VStack::new()
            .distribution(StackDistribution::Center)
            .child(Text::new(format!("Count: {}", count.get())))
            .child(Button::with_interaction_state("Add one", self.add.clone()).on_click(move || {
                count.set(count.get().saturating_add(1));
            }))
    }
}

fn main() -> Result<(), ViewKitError> {
    appcore::run::<Counter>()
}
