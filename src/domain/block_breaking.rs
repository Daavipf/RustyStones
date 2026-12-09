use glam::IVec3;

use super::block::BlockId;

/// Quantidade de estágios visuais de rachadura (0..=9).
pub const BREAK_STAGES: u32 = 10;

/// Intervalo (s) entre a quebra de um bloco e o início do próximo enquanto o botão segue pressionado.
pub const BREAK_COOLDOWN: f32 = 0.25;

/// Resultado de um passo de simulação da quebra.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BreakOutcome {
    /// Nada sendo quebrado (botão solto, sem alvo, bloco inquebrável ou em cooldown).
    Idle,
    /// Progresso em andamento no bloco mirado.
    Progressing,
    /// O tempo de dureza foi atingido: o chamador deve remover o bloco em `IVec3`.
    Broken(IVec3),
}

#[derive(Debug, Clone, Copy)]
struct ActiveBreak {
    pos: IVec3,
    block: BlockId,
    elapsed: f32,
    required: f32,
}

/// Estado de quebra progressiva. Tipo `Copy` de poucos bytes: zero alocações no hot-path.
///
/// Regras (estilo Minecraft):
/// - O progresso só acumula enquanto o botão está pressionado **e** o mesmo bloco continua mirado.
/// - Trocar de bloco (ou o bloco mudar de tipo) reinicia o progresso.
/// - Soltar o botão ou perder o alvo descarta o progresso.
/// - Após quebrar, há um pequeno cooldown antes de começar o próximo bloco.
#[derive(Debug, Clone, Copy, Default)]
pub struct BlockBreaker {
    active: Option<ActiveBreak>,
    cooldown: f32,
}

impl BlockBreaker {
    #[inline]
    pub const fn new() -> Self {
        Self {
            active: None,
            cooldown: 0.0,
        }
    }

    /// Descarta qualquer progresso e cooldown pendentes.
    #[inline]
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Avança a simulação em `dt` segundos.
    ///
    /// - `holding`: botão de quebra pressionado neste frame.
    /// - `target`: bloco atualmente mirado (posição e tipo), ou `None` se o alvo não é um bloco.
    pub fn update(
        &mut self,
        dt: f32,
        holding: bool,
        target: Option<(IVec3, BlockId)>,
    ) -> BreakOutcome {
        if self.cooldown > 0.0 {
            self.cooldown = (self.cooldown - dt).max(0.0);
        }

        let Some((pos, block)) = target.filter(|_| holding) else {
            self.active = None;
            return BreakOutcome::Idle;
        };

        let Some(required) = block.break_time() else {
            self.active = None;
            return BreakOutcome::Idle;
        };

        if self.cooldown > 0.0 {
            self.active = None;
            return BreakOutcome::Idle;
        }

        let same_target = matches!(
            self.active,
            Some(a) if a.pos == pos && a.block == block
        );
        if !same_target {
            self.active = Some(ActiveBreak {
                pos,
                block,
                elapsed: 0.0,
                required,
            });
        }

        let Some(active) = self.active.as_mut() else {
            return BreakOutcome::Idle;
        };

        active.elapsed += dt;
        if active.elapsed >= active.required {
            self.active = None;
            self.cooldown = BREAK_COOLDOWN;
            return BreakOutcome::Broken(pos);
        }

        BreakOutcome::Progressing
    }

    /// Progresso normalizado (`0.0..=1.0`) do bloco em quebra, se houver.
    #[inline]
    pub fn progress(&self) -> Option<f32> {
        self.active.map(|a| {
            if a.required <= 0.0 {
                1.0
            } else {
                (a.elapsed / a.required).clamp(0.0, 1.0)
            }
        })
    }

    /// `(posição, progresso)` para o renderizador; `None` quando não há rachadura a mostrar.
    #[inline]
    pub fn view(&self) -> Option<(IVec3, f32)> {
        let active = self.active.filter(|a| a.elapsed > 0.0)?;
        Some((active.pos, self.progress().unwrap_or(0.0)))
    }
}

/// Converte o progresso (`0.0..=1.0`) no índice do estágio de rachadura (`0..BREAK_STAGES`).
#[inline]
pub fn crack_stage(progress: f32) -> u32 {
    ((progress.clamp(0.0, 1.0) * BREAK_STAGES as f32) as u32).min(BREAK_STAGES - 1)
}
