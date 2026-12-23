use crate::{Documento, LADO};
use std::collections::HashSet;
use std::sync::Arc;

const MAX_PASOS: usize = 200;

pub struct Paso {
    pub nombre: String,
    id: u64,
    doc: Documento,
}

/// Estados completos del documento. Como los bloques se comparten, cada paso solo ocupa
/// lo que cambio.
pub struct Historial {
    pasos: Vec<Paso>,
    pos: usize,
    siguiente: u64,
    guardado: u64,
    /// Tope aproximado de memoria en bytes.
    pub limite: usize,
}

impl Historial {
    pub fn nuevo(nombre: &str, doc: &Documento) -> Self {
        let paso = Paso { nombre: nombre.into(), id: 0, doc: doc.clone() };
        Self { pasos: vec![paso], pos: 0, siguiente: 1, guardado: 0, limite: 1 << 30 }
    }

    /// Guarda el estado `doc`, resultado de la accion `nombre`.
    pub fn registrar(&mut self, nombre: &str, doc: &Documento) {
        self.pasos.truncate(self.pos + 1);
        self.pasos.push(Paso { nombre: nombre.into(), id: self.siguiente, doc: doc.clone() });
        self.siguiente += 1;
        self.podar();
        self.pos = self.pasos.len() - 1;
    }

    fn podar(&mut self) {
        // De lo mas nuevo a lo mas viejo, contando cada bloque una sola vez.
        let mut vistos = HashSet::new();
        let mut total = 0;
        let mut desde = 0;
        for (i, p) in self.pasos.iter().enumerate().rev() {
            for b in p.doc.capas.iter().flat_map(|c| &c.bloques) {
                if vistos.insert(Arc::as_ptr(b) as usize) {
                    total += LADO * LADO * 4;
                }
            }
            if let Some(s) = &p.doc.seleccion
                && vistos.insert(Arc::as_ptr(s) as usize)
            {
                total += s.d.len();
            }
            if total > self.limite && i + 2 < self.pasos.len() {
                desde = i + 1;
                break;
            }
        }
        self.pasos.drain(..desde.max(self.pasos.len().saturating_sub(MAX_PASOS)));
    }

    pub fn pasos(&self) -> &[Paso] {
        &self.pasos
    }
    pub fn pos(&self) -> usize {
        self.pos
    }
    pub fn actual(&self) -> &Documento {
        &self.pasos[self.pos].doc
    }

    pub fn ir_a(&mut self, i: usize) -> Documento {
        self.pos = i.min(self.pasos.len() - 1);
        self.actual().clone()
    }
    pub fn deshacer(&mut self) -> Option<Documento> {
        (self.pos > 0).then(|| self.ir_a(self.pos - 1))
    }
    pub fn rehacer(&mut self) -> Option<Documento> {
        (self.pos + 1 < self.pasos.len()).then(|| self.ir_a(self.pos + 1))
    }

    /// Cambia el estado actual sin crear un paso nuevo (ajustar la tolerancia de la varita).
    pub fn reemplazar(&mut self, doc: &Documento) {
        self.pasos[self.pos].doc = doc.clone();
    }

    /// Identifica el estado actual; cambia con cada paso.
    pub fn id(&self) -> u64 {
        self.pasos[self.pos].id
    }
    pub fn marcar_guardado(&mut self, id: u64) {
        self.guardado = id;
    }
    pub fn modificado(&self) -> bool {
        self.pasos[self.pos].id != self.guardado
    }
}
