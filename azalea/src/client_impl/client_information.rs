use azalea_client::ClientInformation;
use azalea_protocol::packets::game::ServerboundClientInformation;
use tracing::debug;

use crate::{Client, client_impl::error::AzaleaResult};

impl Client {
    /// Tell the server we changed our game options (i.e. render distance, main
    /// hand).
    ///
    /// If this is not set before the login packet, the default will be sent.
    ///
    /// ```rust,no_run
    /// # use azalea::{Client, ClientInformation};
    /// # async fn example(bot: Client) -> Result<(), Box<dyn std::error::Error>> {
    /// bot.set_client_information(ClientInformation {
    ///     view_distance: 2,
    ///     ..Default::default()
    /// });
    /// # Ok(())
    /// # }
    /// ```
    pub fn set_client_information(&self, information: ClientInformation) -> AzaleaResult<()> {
        self.query_self::<&mut ClientInformation, _>(|mut ci| {
            *ci = information.clone();
        })?;

        if self.logged_in() {
            debug!("Sending client information (already logged in): {information:?}");
            self.write_packet(ServerboundClientInformation { information });
        }

        Ok(())
    }
}
