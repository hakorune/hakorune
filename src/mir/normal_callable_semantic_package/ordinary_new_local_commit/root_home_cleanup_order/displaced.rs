//! Order the ended Home and its replacement in an expression exit.
use super::{freeze, InvokeOperation};

/// `normal` selects the temporary Ends out of the acquired Fault sequence.
/// Give the displaced Home the first Normal End, preserving the Fault
/// residuals for that End itself and for every later temporary End.
pub(crate) fn order_displaced_home_v2(
    full: &mut Vec<InvokeOperation>,
    normal: &mut Vec<usize>,
    old: &InvokeOperation,
    replacement_installed: bool,
) -> Result<Option<Vec<Vec<usize>>>, String> {
    let index = full.iter().position(|operation| operation == old)
        .ok_or_else(|| freeze("rebind-expression/old-home-missing"))?;
    if !replacement_installed
        || full.iter().filter(|operation| *operation == old).count() != 1
        || normal.contains(&index)
    {
        return Err(freeze("rebind-expression/old-home-duplicate"));
    }
    if normal.is_empty() {
        normal.push(index);
        return Ok(None);
    }

    let normal_len = normal.len() + 1;
    let displaced = full.remove(index);
    full.insert(0, displaced);
    *normal = (0..normal_len).collect();
    let position = (index + 1).checked_sub(normal_len + 1)
        .ok_or_else(|| freeze("rebind-expression/old-home-order"))?;
    replacement_fault_residuals(full, normal_len, position).map(Some)
}

/// Fault order after a displaced End of a replaced Home. `full` is
/// [displaced, temporaries.., replacement, homes..] and `old_position` is the
/// displaced Home's slot among those homes. A Fault of the displaced End itself
/// keeps acquisition order (replacement first); once it succeeded, the
/// replacement holds the displaced slot, so younger homes unwind before it.
fn replacement_fault_residuals(
    full: &mut Vec<InvokeOperation>,
    normal_len: usize,
    old_position: usize,
) -> Result<Vec<Vec<usize>>, String> {
    let installed = normal_len;
    let homes = installed + 1;
    if normal_len < 2 || full.len() <= installed || old_position > full.len() - homes {
        return Err(freeze("root-cleanup-order/displaced-shape"));
    }
    let duplicate = full.len();
    full.push(full[installed].clone());
    Ok((0..normal_len)
        .map(|step| {
            if step == 0 {
                (1..duplicate).collect()
            } else {
                (step + 1..installed)
                    .chain(homes..homes + old_position)
                    .chain(std::iter::once(duplicate))
                    .chain(homes + old_position..duplicate)
                    .collect()
            }
        })
        .collect())
}
