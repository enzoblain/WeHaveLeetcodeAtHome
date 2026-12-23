// A design answer that returns its own tree, then changes it.
use std::cell::RefCell;
use std::rc::Rc;

struct Keeper {
    kept: Vec<i64>,
    root: Rc<RefCell<TreeNode>>,
}

impl Keeper {
    fn new() -> Self {
        Keeper { kept: vec![1, 1], root: Rc::new(RefCell::new(TreeNode::new(1))) }
    }

    fn values(&self) -> Vec<i64> {
        self.kept.clone()
    }

    fn tree(&self) -> Option<Rc<RefCell<TreeNode>>> {
        Some(self.root.clone())
    }

    fn change(&mut self, value: i64) {
        self.kept = vec![value, value];
        self.root.borrow_mut().val = value;
    }
}
