(module
  (func (export "run") (param i32 i32 i32) (result i32)
    local.get 1 local.get 0 i32.sub local.get 2 i32.const 60 i32.mul i32.div_s))
